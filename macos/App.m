// Copyright © 2026 9hao.maker. See LICENSE.txt.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ServiceManagement/ServiceManagement.h>
extern char *nm_start(const char *, const char *, const char *);
extern char *nm_state(size_t, uint8_t);
extern void nm_free(char *);

#if defined(__arm64__)
static NSString *const architecture = @"macOS · Apple Silicon（arm64）";
#elif defined(__x86_64__)
static NSString *const architecture = @"macOS · Intel（x86_64）";
#else
static NSString *const architecture = @"macOS";
#endif

static NSDictionary *state(NSUInteger index, uint8_t mode) {
    char *json = nm_state(index,mode);
    if (!json) return @{};
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    nm_free(json);
    id object = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
    return [object isKindOfClass:[NSDictionary class]] ? object : @{};
}
static NSTextField *label(NSView *view, NSRect rect, NSString *text, CGFloat size, NSFontWeight weight) {
    NSTextField *t=[NSTextField labelWithString:text]; t.frame=rect;
    t.font=[NSFont systemFontOfSize:size weight:weight];
    t.lineBreakMode=NSLineBreakByTruncatingTail; [view addSubview:t]; return t;
}
static NSButton *button(NSView *view, NSRect rect, NSString *title, id target, SEL action) {
    NSButton *b=[NSButton buttonWithTitle:title target:target action:action];
    b.bezelStyle=NSBezelStyleRounded; b.frame=rect; [view addSubview:b]; return b;
}
static NSWindow *window(NSString *title, CGFloat width, CGFloat height) {
    NSWindow *w=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,width,height)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
    w.title=title; w.releasedWhenClosed=NO; w.backgroundColor=NSColor.controlBackgroundColor;
    [w center]; return w;
}
static NSString *appVersion(void) {
    return [NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleShortVersionString"] ?: @"";
}
static NSTextField *paragraph(NSView *view, NSRect rect, NSString *text, CGFloat size) {
    NSTextField *t=[NSTextField wrappingLabelWithString:text]; t.frame=rect;
    t.font=[NSFont systemFontOfSize:size]; t.selectable=YES; [view addSubview:t]; return t;
}
@interface MatrixView : NSView
@property(copy) NSString *bits;
@property NSUInteger modules;
@end
@implementation MatrixView
- (BOOL)isFlipped {return YES;}
- (void)drawRect:(NSRect)dirty {
    [NSColor.whiteColor setFill]; NSRectFill(self.bounds);
    NSUInteger n=self.modules; if(!n || self.bits.length!=n*n) return;
    CGFloat scale=self.window.backingScaleFactor;
    CGFloat unit=floor(self.bounds.size.width*scale/(n+8))/scale;
    if(unit<1/scale) unit=1/scale;
    CGFloat start=floor((self.bounds.size.width-unit*n)*scale/2)/scale;
    [NSColor.blackColor setFill];
    for(NSUInteger i=0;i<n*n;i++) if([self.bits characterAtIndex:i]=='1')
        NSRectFill(NSMakeRect(start+(i%n)*unit,start+(i/n)*unit,unit,unit));
}
@end

@interface Desktop : NSObject <NSApplicationDelegate,NSMenuDelegate> {
    NSStatusItem *item;
    NSMenuItem *login;
    NSWindow *mainWindow, *sheet;
    NSButton *route, *copyAddress, *download, *pair, *permission, *copyLink;
    NSTextField *status, *caption, *detail, *heading;
    MatrixView *qr;
    NSUInteger index;
    uint8_t mode;
    NSString *currentAddress, *shareText, *lastQR;
}
@end
@implementation Desktop
- (void)message:(NSString *)title detail:(NSString *)text close:(SEL)close {
    NSWindow *w=window(title,380,190); NSView *v=w.contentView;
    paragraph(v,NSMakeRect(22,62,336,106),text,13);
    NSButton *ok=button(v,NSMakeRect(266,16,92,32),@"关闭",self,close); ok.keyEquivalent=@"\r";
    [NSApp activateIgnoringOtherApps:YES]; [w makeKeyAndOrderFront:nil];
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    NSBundle *bundle=NSBundle.mainBundle;
    NSString *home=[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/novmic-lite"];
    NSString *name=NSHost.currentHost.localizedName ?: @"Mac";
    NSString *resourcePath = bundle.resourcePath ?: bundle.bundlePath ?: @"";
    char *error=nm_start(home.UTF8String,resourcePath.UTF8String,name.UTF8String);
    if(error){NSString *reason=[NSString stringWithUTF8String:error]; nm_free(error);
        [self message:@"无法启动 novmic Lite" detail:[reason stringByAppendingString:@"\n\n请检查是否已在菜单栏运行。"] close:@selector(quit:)];
        return;}
    NSImage *icon=[[NSImage alloc] initWithContentsOfFile:[bundle pathForResource:@"AppIcon" ofType:@"icns"]];
    item=[NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    NSImage *mark=[icon copy]; mark.size=NSMakeSize(17,17); item.button.image=mark;
    if(!mark) item.button.title=@"N";
    NSMenu *menu=[[NSMenu alloc] initWithTitle:@"novmic Lite"]; menu.delegate=self;
    NSArray *actions=@[@[@"打开主窗口",@"show:"],@[@"配对手机",@"pair:"],@[@"下载手机端",@"download:"],@[],
        @[@"登录时启动",@"login:"],@[@"辅助功能权限…",@"authorize:"],@[@"运行日志",@"logs:"],@[@"关于 novmic Lite",@"about:"],@[],@[@"退出",@"quit:"]];
    for(NSArray *entry in actions){
        if(!entry.count){[menu addItem:NSMenuItem.separatorItem];continue;}
        NSMenuItem *mi=[menu addItemWithTitle:entry[0] action:NSSelectorFromString(entry[1]) keyEquivalent:@""];
        mi.target=self; if(mi.action==@selector(login:)) login=mi;
    }
    item.menu=menu;
    mainWindow=window(@"novmic Lite",336,178);
    NSView *v=mainWindow.contentView;
    NSImageView *logo=[NSImageView imageViewWithImage:icon ?: NSApp.applicationIconImage];
    logo.frame=NSMakeRect(17,119,40,40); [v addSubview:logo];
    NSTextField *host=label(v,NSMakeRect(66,139,154,21),name,16,NSFontWeightSemibold); host.toolTip=name;
    label(v,NSMakeRect(66,119,156,17),@"本机 · 局域网直连",11,NSFontWeightRegular).textColor=NSColor.secondaryLabelColor;
    status=label(v,NSMakeRect(219,131,98,19),@"等待连接",12,NSFontWeightMedium); status.alignment=NSTextAlignmentRight;
    route=button(v,NSMakeRect(12,75,232,36),@"正在检测网络",self,@selector(next:));
    route.font=[NSFont monospacedDigitSystemFontOfSize:13 weight:NSFontWeightRegular];
    copyAddress=button(v,NSMakeRect(245,75,79,36),@"复制",self,@selector(copyAddress:));
    download=button(v,NSMakeRect(12,37,154,36),@"下载手机端",self,@selector(download:));
    download.contentTintColor=NSColor.systemBlueColor;
    pair=button(v,NSMakeRect(170,37,154,36),@"配对手机",self,@selector(pair:)); pair.keyEquivalent=@"\r";
    permission=button(v,NSMakeRect(12,8,312,24),@"",self,@selector(authorize:));
    permission.bordered=NO; permission.font=[NSFont systemFontOfSize:12];
    sheet=window(@"配对手机",356,432); v=sheet.contentView;
    heading=label(v,NSMakeRect(8,396,340,21),@"",14,NSFontWeightSemibold); heading.alignment=NSTextAlignmentCenter;
    qr=[[MatrixView alloc] initWithFrame:NSMakeRect(28,92,300,300)]; [v addSubview:qr];
    detail=label(v,NSMakeRect(8,66,340,21),@"",15,NSFontWeightMedium); detail.alignment=NSTextAlignmentCenter;
    caption=label(v,NSMakeRect(8,44,340,18),@"",12,NSFontWeightRegular); caption.alignment=NSTextAlignmentCenter;
    caption.textColor=NSColor.secondaryLabelColor;
    copyLink=button(v,NSMakeRect(96,8,164,34),@"",self,@selector(copyLink:));
    [self refresh:nil]; [self show:nil];
    [NSTimer scheduledTimerWithTimeInterval:1 target:self selector:@selector(refresh:) userInfo:nil repeats:YES];
}
- (void)refresh:(id)sender {
    NSDictionary *s=state(index,0); currentAddress=s[@"address"];
    BOOL multi=[s[@"count"] unsignedIntegerValue]>1;
    NSInteger count=[s[@"online"] integerValue];
    status.stringValue=count?[NSString stringWithFormat:@"已连接 · %ld",(long)count]:@"等待连接";
    status.textColor=count?NSColor.systemGreenColor:NSColor.systemBlueColor;
    item.button.toolTip=[@"novmic Lite · " stringByAppendingString:status.stringValue];
    route.title=currentAddress?(multi?[currentAddress stringByAppendingString:@"  ⇄"]:currentAddress):@"请检查局域网或 9757 端口";
    route.toolTip=multi?@"点击切换网卡":@"手机与电脑请连接同一局域网";
    copyAddress.enabled=download.enabled=pair.enabled=currentAddress!=nil;
    BOOL trusted=AXIsProcessTrusted();
    permission.title=trusted?@"已授权辅助功能 · 请点入目标输入框":@"开启辅助功能以接收文字  ›";
    permission.contentTintColor=trusted?NSColor.secondaryLabelColor:NSColor.systemBlueColor;
    if(!sheet.visible){ lastQR=nil;shareText=nil;qr.bits=nil;detail.stringValue=@"";return; }
    NSString *key=[NSString stringWithFormat:@"%d/%@/%@/%@",mode,currentAddress,s[@"count"],s[@"ips"]];
    if([lastQR isEqualToString:key])return;
    lastQR=key; s=state(index,mode);
    BOOL pairing=mode==1;
    sheet.title=pairing?@"配对手机":@"下载手机端";
    heading.stringValue=pairing?@"用 novmic Lite 扫码连接":@"用手机浏览器扫码下载";
    qr.bits=s[@"bits"]; qr.modules=[s[@"width"] unsignedIntegerValue]; [qr setNeedsDisplay:YES];
    shareText=pairing?s[@"pin"]:s[@"url"];
    detail.stringValue=qr.bits?(pairing && shareText.length?[@"配对码  " stringByAppendingString:shareText]:[@"Android · " stringByAppendingString:appVersion()]):@"当前没有可用地址";
    caption.stringValue=s[@"address"] ?: @"检查局域网连接后重试";
    copyLink.title=pairing?@"复制配对码":@"复制下载链接"; copyLink.enabled=shareText!=nil;
}
- (void)next:(id)sender {NSUInteger n=[state(index,0)[@"count"] unsignedIntegerValue]; if(n>1){index=(index+1)%n;[self refresh:nil];}}
- (void)copyText:(NSString *)s {if(s){[NSPasteboard.generalPasteboard clearContents];[NSPasteboard.generalPasteboard setString:s forType:NSPasteboardTypeString];}}
- (void)copyAddress:(id)sender {[self copyText:currentAddress];}
- (void)copyLink:(id)sender {[self copyText:shareText];}
- (void)show:(id)sender {[NSApp activateIgnoringOtherApps:YES]; [mainWindow makeKeyAndOrderFront:nil];}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {[self show:nil]; return YES;}
- (void)openCode:(uint8_t)value {mode=value; lastQR=nil; [NSApp activateIgnoringOtherApps:YES]; [sheet makeKeyAndOrderFront:nil]; [self refresh:nil];}
- (void)pair:(id)sender {[self openCode:1];}
- (void)download:(id)sender {[self openCode:2];}
- (void)authorize:(id)sender {
    if(!AXIsProcessTrusted()) AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)@{(__bridge NSString *)kAXTrustedCheckOptionPrompt:@YES});
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"]];
}
- (NSString *)logPath {
    return [[[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/novmic-lite"] stringByAppendingPathComponent:@"logs"] stringByAppendingPathComponent:@"novmic-lite.log"];
}
- (void)logs:(id)sender {
    NSString *path=[self logPath];
    NSFileManager *fm=[NSFileManager defaultManager];
    if([fm fileExistsAtPath:path]){
        [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:path]];
    } else {
        NSString *dir=[path stringByDeletingLastPathComponent];
        [fm createDirectoryAtPath:dir withIntermediateDirectories:YES attributes:nil error:nil];
        [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:dir isDirectory:YES]];
    }
}
- (void)menuWillOpen:(NSMenu *)menu {
    if (@available(macOS 13.0, *)) {
    SMAppServiceStatus s=SMAppService.mainAppService.status;
    login.state=s==SMAppServiceStatusEnabled?NSControlStateValueOn:NSControlStateValueOff;
    login.title=s==SMAppServiceStatusRequiresApproval?@"登录时启动（待批准）":@"登录时启动";
    }
}
- (void)login:(id)sender {
    if (@available(macOS 13.0, *)) {
    SMAppService *service=SMAppService.mainAppService; NSError *err=nil;
    if(service.status==SMAppServiceStatusEnabled) [service unregisterAndReturnError:&err];
    else if(service.status!=SMAppServiceStatusRequiresApproval) [service registerAndReturnError:&err];
    if(service.status==SMAppServiceStatusRequiresApproval) [SMAppService openSystemSettingsLoginItems];
    else if(err) [self message:@"请将应用移入“应用程序”后重试" detail:err.localizedDescription close:@selector(closeMessage:)];
    } else {
        [self message:@"系统版本过低" detail:@"登录时启动需要 macOS 13 或更高版本。" close:@selector(closeMessage:)];
    }
}
- (void)about:(id)sender {
    NSWindow *w=window(@"关于 novmic Lite",400,280); NSView *v=w.contentView;
    NSImageView *logo=[NSImageView imageViewWithImage:NSApp.applicationIconImage];
    logo.frame=NSMakeRect(22,208,48,48); [v addSubview:logo];
    label(v,NSMakeRect(84,230,290,24),[@"novmic Lite  " stringByAppendingString:appVersion()],17,NSFontWeightSemibold);
    label(v,NSMakeRect(84,208,290,20),architecture,12,NSFontWeightRegular).textColor=NSColor.secondaryLabelColor;
    NSString *about=[NSString stringWithFormat:@"© 2026 9hao.maker（GitHub @starxxy）\n个人非商业免费，商用须取得书面授权。\n仅限可信局域网，文字为明文传输。\n\n运行日志：%@",[self logPath]];
    paragraph(v,NSMakeRect(22,60,356,132),about,12);
    button(v,NSMakeRect(22,20,78,32),@"使用许可",self,@selector(openLicense:));
    button(v,NSMakeRect(104,20,88,32),@"第三方声明",self,@selector(openNotices:));
    button(v,NSMakeRect(196,20,78,32),@"运行日志",self,@selector(logs:));
    NSButton *ok=button(v,NSMakeRect(284,20,94,32),@"关闭",self,@selector(closeMessage:)); ok.keyEquivalent=@"\r";
    [NSApp activateIgnoringOtherApps:YES]; [w makeKeyAndOrderFront:nil];
}
- (void)openResource:(NSString *)name {
    NSURL *url=[NSBundle.mainBundle URLForResource:name withExtension:@"txt"];
    if(url) [NSWorkspace.sharedWorkspace openURL:url];
}
- (void)openLicense:(id)sender {[self openResource:@"LICENSE"];}
- (void)openNotices:(id)sender {[self openResource:@"THIRD-PARTY"];}
- (void)closeMessage:(id)sender {
    NSButton *source = sender;
    [source.window close];
}
- (void)quit:(id)sender {[NSApp terminate:nil];}
@end
int main(void) {
    @autoreleasepool {
        NSApplication *app=NSApplication.sharedApplication;
        __attribute__((objc_precise_lifetime)) Desktop *desktop=[Desktop new];
        app.delegate=desktop; [app run];
    }
    return 0;
}
