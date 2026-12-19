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
static uint64_t nm_pb_gen = 0;
static NSInteger nm_pb_written_count = -1;
static NSArray<NSDictionary<NSPasteboardType, NSData *> *> *nm_pb_backup = nil;
static NSLock *nm_pb_lock = nil;

static void nm_init_pb_lock(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        nm_pb_lock = [[NSLock alloc] init];
    });
}

static bool nm_has_newline(NSString *s) {
    for (NSUInteger i = 0; i < s.length; i++) {
        unichar c = [s characterAtIndex:i];
        if (c == '\r' || c == '\n') return true;
    }
    return false;
}

static NSString *nm_normalize_lf(NSString *s) {
    NSString *tmp = [s stringByReplacingOccurrencesOfString:@"\r\n" withString:@"\n"];
    return [tmp stringByReplacingOccurrencesOfString:@"\r" withString:@"\n"];
}

static NSArray<NSDictionary<NSPasteboardType, NSData *> *> *nm_snapshot_pasteboard(NSPasteboard *pb) {
    NSMutableArray *items = [NSMutableArray array];
    for (NSPasteboardItem *item in pb.pasteboardItems) {
        NSMutableDictionary<NSPasteboardType, NSData *> *entry = [NSMutableDictionary dictionary];
        for (NSPasteboardType type in item.types) {
            NSData *data = [item dataForType:type];
            if (data) entry[type] = data;
        }
        if (entry.count > 0) [items addObject:entry];
    }
    return items;
}

static void nm_restore_pasteboard(uint64_t gen, NSInteger expectedCount) {
    nm_init_pb_lock();
    NSArray<NSDictionary<NSPasteboardType, NSData *> *> *backup = nil;
    [nm_pb_lock lock];
    if (nm_pb_gen == gen && nm_pb_backup != nil) {
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        if (pb.changeCount == expectedCount) {
            backup = nm_pb_backup;
        }
        nm_pb_backup = nil;
        nm_pb_written_count = -1;
    }
    [nm_pb_lock unlock];
    if (!backup) return;

    NSPasteboard *pb = [NSPasteboard generalPasteboard];
    if (pb.changeCount != expectedCount) return;
    [pb clearContents];
    if (backup.count > 0) {
        NSMutableArray<NSPasteboardItem *> *restored = [NSMutableArray arrayWithCapacity:backup.count];
        for (NSDictionary<NSPasteboardType, NSData *> *entry in backup) {
            NSPasteboardItem *item = [[NSPasteboardItem alloc] init];
            for (NSPasteboardType type in entry) {
                [item setData:entry[type] forType:type];
            }
            [restored addObject:item];
        }
        [pb writeObjects:restored];
    }
}

static bool nm_write_multiline(uintptr_t focus, bool clear, size_t back, NSString *s, bool enter) {
    nm_init_pb_lock();
    NSPasteboard *pb = [NSPasteboard generalPasteboard];
    uint64_t myGen = 0;
    NSInteger writtenCount = -1;

    [nm_pb_lock lock];
    if (nm_pb_backup == nil || pb.changeCount != nm_pb_written_count) {
        nm_pb_backup = nm_snapshot_pasteboard(pb);
    }
    NSString *normalized = nm_normalize_lf(s);
    [pb clearContents];
    NSPasteboardItem *item = [[NSPasteboardItem alloc] init];
    [item setString:normalized forType:NSPasteboardTypeString];
    // Mark paste payload as transient so clipboard history managers ignore it.
    [item setData:[NSData data] forType:@"org.nspasteboard.TransientType"];
    [item setData:[NSData data] forType:@"org.nspasteboard.AutoGeneratedType"];
    BOOL wrote = [pb writeObjects:@[item]];
    if (!wrote) {
        NSArray<NSDictionary<NSPasteboardType, NSData *> *> *rollback = nm_pb_backup;
        nm_pb_backup = nil;
        nm_pb_written_count = -1;
        [nm_pb_lock unlock];
        if (rollback.count > 0) {
            NSMutableArray<NSPasteboardItem *> *restored = [NSMutableArray arrayWithCapacity:rollback.count];
            for (NSDictionary<NSPasteboardType, NSData *> *entry in rollback) {
                NSPasteboardItem *r = [[NSPasteboardItem alloc] init];
                for (NSPasteboardType type in entry) {
                    [r setData:entry[type] forType:type];
                }
                [restored addObject:r];
            }
            [pb clearContents];
            [pb writeObjects:restored];
        }
        return false;
    }
    writtenCount = pb.changeCount;
    nm_pb_written_count = writtenCount;
    myGen = ++nm_pb_gen;
    [nm_pb_lock unlock];

    CGEventFlags modifiers = kCGEventFlagMaskShift | kCGEventFlagMaskControl | kCGEventFlagMaskAlternate | kCGEventFlagMaskCommand;
    if (clear) {
        if (nm_focus() != focus || (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) || !key(0, kCGEventFlagMaskCommand, NULL, 0)) {
            nm_restore_pasteboard(myGen, writtenCount);
            return false;
        }
    }
    for (size_t i = 0; i < back; i++) {
        if (i && i % 32 == 0 && nm_focus() != focus) {
            nm_restore_pasteboard(myGen, writtenCount);
            return false;
        }
        if (!key(51, 0, NULL, 0)) {
            nm_restore_pasteboard(myGen, writtenCount);
            return false;
        }
        if (i % 16 == 15) usleep(3000);
    }
    if (clear || back > 0) usleep(25000);

    if (nm_focus() != focus || (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) || !key(9, kCGEventFlagMaskCommand, NULL, 0)) {
        nm_restore_pasteboard(myGen, writtenCount);
        return false;
    }

    bool ok = true;
    if (enter) {
        usleep(80000);
        ok = (nm_focus() == focus && !(CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers) && key(36, 0, NULL, 0));
    }

    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(450 * NSEC_PER_MSEC)),
                   dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
        nm_restore_pasteboard(myGen, writtenCount);
    });
    return ok;
}

bool nm_write(uintptr_t focus, bool clear, size_t back, const void *bytes, size_t len, bool enter) {
    @autoreleasepool {
        NSString *s = decoded(bytes,len);
        CGEventFlags modifiers = kCGEventFlagMaskShift | kCGEventFlagMaskControl | kCGEventFlagMaskAlternate | kCGEventFlagMaskCommand;
        if (!s || !focus || focus != nm_focus() || (CGEventSourceFlagsState(kCGEventSourceStateCombinedSessionState) & modifiers)) return false;
        if (nm_has_newline(s)) {
            return nm_write_multiline(focus, clear, back, s, enter);
        }
        if (clear && !key(0,kCGEventFlagMaskCommand,NULL,0)) return false;
        for (size_t i=0; i<back; i++) {
            if (i && i%32==0 && nm_focus()!=focus) return false;
            if (!key(51,0,NULL,0)) return false;
            if (i%16==15) usleep(3000);
        }
        for (NSUInteger i=0; i<s.length;) {
            if (nm_focus()!=focus) return false;
            UniChar buf[20];
            NSUInteger n = 0;
            while (n < 20 && i + n < s.length) {
                unichar c = [s characterAtIndex:i + n];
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
