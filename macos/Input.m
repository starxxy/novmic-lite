// Copyright © 2026 9hao.maker. See LICENSE.txt.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <unistd.h>

// Called on worker threads only, serialized by the Rust delivery mutex. Compare
// the actual accessibility element so changing fields also invalidates edits.
static AXUIElementRef previous;
static pid_t owner;
static uintptr_t generation;
uintptr_t nm_focus(void) {
    if (!AXIsProcessTrusted()) return 0;
    AXUIElementRef system = AXUIElementCreateSystemWide();
    CFTypeRef field = NULL, subrole = NULL;
    AXUIElementSetMessagingTimeout(system, 0.35);
    AXError err = AXUIElementCopyAttributeValue(system, kAXFocusedUIElementAttribute, &field);
    CFRelease(system);
    if (err != kAXErrorSuccess || !field) return 0;
    pid_t pid = 0;
    AXUIElementGetPid((AXUIElementRef)field, &pid);
    AXUIElementCopyAttributeValue((AXUIElementRef)field, kAXSubroleAttribute, &subrole);
    bool secure = subrole && CFEqual(subrole, kAXSecureTextFieldSubrole);
    if (subrole) CFRelease(subrole);
    if (pid <= 0 || pid == getpid() || secure) { CFRelease(field); return 0; }
    if (!previous || owner != pid || !CFEqual(previous, field)) {
        if (previous) CFRelease(previous);
        previous = (AXUIElementRef)field;
        owner = pid;
        generation++;
    } else CFRelease(field);
    return generation;
}
static NSString *decoded(const void *bytes, size_t len) {
    return [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
}
size_t nm_count(const void *bytes, size_t len) {
    @autoreleasepool {
        NSString *s = decoded(bytes,len);
        NSUInteger count = 0;
        for (NSUInteger i=0; i<s.length; count++) i=NSMaxRange([s rangeOfComposedCharacterSequenceAtIndex:i]);
        return count;
    }
}
static bool key(CGKeyCode code, CGEventFlags flags, const UniChar *text, size_t len) {
    CGEventRef down = CGEventCreateKeyboardEvent(NULL,code,true);
    CGEventRef up = CGEventCreateKeyboardEvent(NULL,code,false);
    if (!down || !up) { if(down) CFRelease(down); if(up) CFRelease(up); return false; }
    CGEventSetFlags(down,flags);
    CGEventSetFlags(up,flags);
    if (len) {
        CGEventKeyboardSetUnicodeString(down,len,text);
        CGEventKeyboardSetUnicodeString(up,len,text);
    }
    CGEventPostToPid(owner,down);
    CGEventPostToPid(owner,up);
    CFRelease(down); CFRelease(up);
    return true;
}
bool nm_write(uintptr_t focus, bool clear, size_t back, const void *bytes, size_t len, bool enter) {
    @autoreleasepool {
        NSString *s = decoded(bytes,len);
        CGEventFlags modifiers = kCGEventFlagMaskShift | kCGEventFlagMaskControl | kCGEventFlagMaskAlternate | kCGEventFlagMaskCommand;
        if (!s || !focus || focus != nm_focus() || (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers)) return false;
        if (clear && !key(0,kCGEventFlagMaskCommand,NULL,0)) return false;
        for (size_t i=0; i<back; i++) {
            if (i && i%32==0 && nm_focus()!=focus) return false;
            if (!key(51,0,NULL,0)) return false;
            if (i%16==15) usleep(3000);
        }
        for (NSUInteger i=0; i<s.length;) {
            if (nm_focus()!=focus) return false;
            unichar ch = [s characterAtIndex:i];
            if (ch == '\r' || ch == '\n') {
                if (!key(36,0,NULL,0)) return false;
                i += (ch == '\r' && i + 1 < s.length && [s characterAtIndex:i + 1] == '\n') ? 2 : 1;
                usleep(2000);
                continue;
            }
            UniChar buf[20];
            NSUInteger n = 0;
            while (n < 20 && i + n < s.length) {
                unichar c = [s characterAtIndex:i + n];
                if (c == '\r' || c == '\n') break;
                if (n == 19 && CFStringIsSurrogateHighCharacter(c)) break;
                buf[n++] = c;
            }
            if (!n || !key(0,0,buf,n)) return false;
            i+=n;
            if (i%160==0) usleep(1000);
        }
        return !enter || (nm_focus()==focus && key(36,0,NULL,0));
    }
}
