// Copyright © 2026 9hao.maker. See LICENSE.txt.
@file:Suppress("DEPRECATION")
package com.novamic.lite

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.hardware.Camera
import android.net.*
import android.os.Bundle
import android.util.Log
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.Gravity
import android.widget.*
import com.google.zxing.*
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File

private fun decode(source: LuminanceSource): String? = try {
    QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source)), mapOf(DecodeHintType.TRY_HARDER to true)).text
} catch (_: ReaderException) { null }

class MainActivity : FlutterActivity() {
    private var reply: MethodChannel.Result? = null
    private val net by lazy { getSystemService(ConnectivityManager::class.java) }
    private var monitor: ConnectivityManager.NetworkCallback? = null
    override fun onStart() {
        super.onStart()
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(wifi: Network) {
                runOnUiThread { if (monitor === this) runCatching { net.bindProcessToNetwork(wifi) } }
            }
            override fun onLost(wifi: Network) {
                runOnUiThread { if (monitor === this && net.boundNetworkForProcess == wifi) runCatching { net.bindProcessToNetwork(null) } }
            }
        }
        monitor = cb
        val filter = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
        runCatching { net.registerNetworkCallback(filter,cb) }.onFailure {
            monitor=null
            Log.w("novmic", "network callback registration failed")
        }
    }
    override fun onStop() {
        val prior=monitor
        monitor=null
        if(prior!=null) runCatching { net.unregisterNetworkCallback(prior) }
        runCatching { net.bindProcessToNetwork(null) }
        super.onStop()
    }
    override fun configureFlutterEngine(engine: FlutterEngine) {
        super.configureFlutterEngine(engine)
        MethodChannel(engine.dartExecutor.binaryMessenger,"novmic/scan").setMethodCallHandler { call, result ->
            if(reply!=null){result.error("busy","请先完成当前扫码",null);return@setMethodCallHandler}
            reply=result
            try {
                when(call.method){
                    "camera" -> startActivityForResult(Intent(this,ScanActivity::class.java),8101)
                    "image" -> startActivityForResult(Intent(Intent.ACTION_GET_CONTENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE),8102)
                    else -> {reply=null;result.notImplemented()}
                }
            }catch(_:Exception){
                Log.w("novmic", "cannot open camera or gallery")
                reply=null;result.error("open","无法打开相机或相册",null)
            }
        }
        MethodChannel(engine.dartExecutor.binaryMessenger,"novmic/logs").setMethodCallHandler { call, result ->
            if(call.method!="dir"){result.notImplemented();return@setMethodCallHandler}
            try {
                val dir=File(getExternalFilesDir(null) ?: filesDir,"logs")
                if(!dir.exists() && !dir.mkdirs()) error("mkdirs")
                result.success(dir.absolutePath)
            } catch (_: Exception) {
                Log.w("novmic", "cannot resolve log directory")
                result.error("logs","无法获取日志目录",null)
            }
        }
    }
    override fun onActivityResult(request:Int,status:Int,data:Intent?){
        if(request!=8101 && request!=8102){super.onActivityResult(request,status,data);return}
        val r=reply ?: return
        reply=null
        if(status!=Activity.RESULT_OK){r.success(null);return}
        if(request==8101){r.success(data?.getStringExtra("text"));return}
        val uri=data?.data
        if(uri==null || uri.scheme!="content"){r.success("");return}
        Thread {
            val value=runCatching {
                val opts=BitmapFactory.Options().apply { inJustDecodeBounds=true }
                contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it,null,opts) }
                require(opts.outWidth>0 && opts.outHeight>0)
                while(maxOf(opts.outWidth,opts.outHeight)/opts.inSampleSize.coerceAtLeast(1)>1800)opts.inSampleSize=opts.inSampleSize.coerceAtLeast(1)*2
                opts.inJustDecodeBounds=false
                val bmp=contentResolver.openInputStream(uri)?.use {BitmapFactory.decodeStream(it,null,opts)} ?: error("image")
                val w=bmp.width; val h=bmp.height
                val pixels=IntArray(w*h)
                bmp.getPixels(pixels,0,w,0,0,w,h);bmp.recycle()
                decode(RGBLuminanceSource(w,h,pixels))
            }.getOrNull()
            runOnUiThread { r.success(value ?: "") }
        }.start()
    }
}

class ScanActivity : Activity(), SurfaceHolder.Callback {
    private lateinit var surface: SurfaceView
    private var camera:Camera?=null
    private var visible=false
    override fun onCreate(savedInstanceState:Bundle?) {
        super.onCreate(savedInstanceState)
        surface=SurfaceView(this)
        surface.holder.addCallback(this)
        val layout=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL;setBackgroundColor(0xff10233b.toInt()) }
        layout.addView(TextView(this).apply {text="请将电脑上的配对二维码放入画面";textSize=17f;gravity=Gravity.CENTER;setTextColor(-1);setPadding(12,60,12,52)})
        layout.addView(surface,LinearLayout.LayoutParams(-1,0,1f))
        layout.addView(Button(this).apply { text="取消扫码";setOnClickListener{finish()} })
        setContentView(layout)
        if(!allowed())requestPermissions(arrayOf(android.Manifest.permission.CAMERA),29)
    }
    private fun allowed()=checkSelfPermission(android.Manifest.permission.CAMERA)==PackageManager.PERMISSION_GRANTED
    override fun onRequestPermissionsResult(requestCode:Int,permissions:Array<out String>,grantResults:IntArray){
        super.onRequestPermissionsResult(requestCode,permissions,grantResults)
        if(allowed())open() else fail()
    }
    private fun fail(){setResult(RESULT_OK,Intent().putExtra("text",""));finish()}
    private fun release(){val old=camera;camera=null;old?.release()}
    override fun onResume(){super.onResume();visible=true;open()}
    override fun onPause(){visible=false;release();super.onPause()}
    override fun surfaceCreated(holder:SurfaceHolder){open()}
    override fun surfaceDestroyed(holder:SurfaceHolder){release()}
    override fun surfaceChanged(holder:SurfaceHolder,format:Int,width:Int,height:Int){}
    private fun open(){
        if(isFinishing||camera!=null||!visible||!surface.holder.surface.isValid||!allowed())return
        try{
            val c=Camera.open();camera=c
            val p=c.parameters
            val size=p.supportedPreviewSizes.minByOrNull { kotlin.math.abs(it.width-1280) }!!
            p.setPreviewSize(size.width,size.height)
            if(p.supportedFocusModes?.contains("continuous-picture")==true)p.focusMode="continuous-picture"
            c.parameters=p
            val info=Camera.CameraInfo();Camera.getCameraInfo(0,info)
            c.setDisplayOrientation((info.orientation+360-windowManager.defaultDisplay.rotation*90)%360)
            c.setPreviewDisplay(surface.holder);c.startPreview()
            fun frame(){
                if(camera!==c)return
                c.setOneShotPreviewCallback { bytes,_ ->
                    if(bytes==null||camera!==c)return@setOneShotPreviewCallback
                    Thread {
                        val value=runCatching {decode(PlanarYUVLuminanceSource(bytes,size.width,size.height,0,0,size.width,size.height,false))}.getOrNull()
                        runOnUiThread {
                            if(camera===c && !isFinishing){
                                if(value==null)surface.postDelayed({frame()},140)
                                else {setResult(RESULT_OK,Intent().putExtra("text",value));finish()}
                            }
                        }
                    }.start()
                }
            }
            frame()
        }catch(_:Exception){
            Log.w("novmic", "camera open failed")
            release();fail()
        }
    }
}
