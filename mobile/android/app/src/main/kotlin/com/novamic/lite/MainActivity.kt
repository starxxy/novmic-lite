// Copyright © 2026 9hao.maker. See LICENSE.txt.
@file:Suppress("DEPRECATION")
package com.novamic.lite

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.graphics.ImageFormat
import android.hardware.Camera
import android.net.*
import android.os.Bundle
import android.util.Log
import android.view.Surface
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
    private var networkEvents: MethodChannel? = null
    private var bound: Network? = null
    private var addresses = emptySet<LinkAddress>()
    private fun broadcastAddress(): String? {
        val link = addresses.firstOrNull() ?: return null
        val prefix = link.prefixLength
        if (prefix !in 1..30) return "255.255.255.255"
        val bytes = link.address.address
        for (bit in prefix until 32) {
            val i = bit / 8
            bytes[i] = (bytes[i].toInt() or (128 shr (bit % 8))).toByte()
        }
        return java.net.InetAddress.getByAddress(bytes).hostAddress
    }
    private fun localNetwork(network: Network): Boolean {
        val caps = net.getNetworkCapabilities(network) ?: return false
        return !caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN) &&
            (caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET))
    }
    private fun bindLocal(candidate: Network?, notify: Boolean = true) {
        val current = candidate?.let { net.getLinkProperties(it) }?.linkAddresses
            ?.filter { it.address is java.net.Inet4Address }?.toSet().orEmpty()
        if (candidate == bound && current == addresses && notify) return
        if (!runCatching { net.bindProcessToNetwork(candidate) }.getOrDefault(false)) {
            Log.w("novmic", "local network binding failed")
            return
        }
        bound = candidate
        addresses = current
        if (notify) networkEvents?.invokeMethod("changed", broadcastAddress())
    }
    override fun onStart() {
        super.onStart()
        // Bind synchronously before onResume. The initial callback for this
        // same network must not interrupt a just-started QR verification.
        bindLocal(net.allNetworks.firstOrNull { localNetwork(it) }, notify = false)
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                runOnUiThread {
                    if (monitor === this && localNetwork(network)) {
                        bindLocal(network)
                    }
                }
            }
            override fun onLost(network: Network) {
                runOnUiThread {
                    if (monitor === this && bound == network) {
                        bindLocal(net.allNetworks.firstOrNull { it != network && localNetwork(it) })
                    }
                }
            }
            override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
                runOnUiThread {
                    if (monitor === this && (bound == network || bound == null) && localNetwork(network)) {
                        bindLocal(network)
                    }
                }
            }
        }
        monitor = cb
        val filter = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .build()
        runCatching { net.registerNetworkCallback(filter,cb) }.onFailure {
            monitor=null
            Log.w("novmic", "network callback registration failed")
        }
        // Also refresh the snapshot when Wi-Fi changed behind the scanner.
        networkEvents?.invokeMethod("bound", if (monitor == null) "255.255.255.255" else broadcastAddress())
    }
    override fun onStop() {
        val prior=monitor
        monitor=null
        if(prior!=null) runCatching { net.unregisterNetworkCallback(prior) }
        bindLocal(null, notify = false)
        super.onStop()
    }
    override fun configureFlutterEngine(engine: FlutterEngine) {
        super.configureFlutterEngine(engine)
        networkEvents = MethodChannel(engine.dartExecutor.binaryMessenger, "novmic/network")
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
    override fun cleanUpFlutterEngine(engine: FlutterEngine) {
        networkEvents = null
        super.cleanUpFlutterEngine(engine)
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
            val info=Camera.CameraInfo()
            val count=Camera.getNumberOfCameras()
            require(count>0)
            var selected=0
            for(i in 0 until count){
                Camera.getCameraInfo(i,info)
                if(info.facing==Camera.CameraInfo.CAMERA_FACING_BACK){selected=i;break}
            }
            Camera.getCameraInfo(selected,info)
            val c=Camera.open(selected);camera=c
            val p=c.parameters
            if(p.supportedPreviewFormats?.contains(ImageFormat.NV21)==true)p.previewFormat=ImageFormat.NV21
            val size=p.supportedPreviewSizes.minByOrNull { kotlin.math.abs(it.width-1280) }!!
            p.setPreviewSize(size.width,size.height)
            val modes=p.supportedFocusModes
            when{
                modes?.contains("continuous-picture")==true -> p.focusMode="continuous-picture"
                modes?.contains("continuous-video")==true -> p.focusMode="continuous-video"
                modes?.contains("auto")==true -> p.focusMode="auto"
            }
            c.parameters=p
            val degrees=when(windowManager.defaultDisplay.rotation){
                Surface.ROTATION_90 -> 90
                Surface.ROTATION_180 -> 180
                Surface.ROTATION_270 -> 270
                else -> 0
            }
            val orientation=if(info.facing==Camera.CameraInfo.CAMERA_FACING_FRONT)(info.orientation+degrees)%360 else (info.orientation-degrees+360)%360
            c.setDisplayOrientation(orientation)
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
