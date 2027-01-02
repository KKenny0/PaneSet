#![allow(non_upper_case_globals, non_camel_case_types, dead_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{self, NonNull};

pub type CFTypeRef = *const c_void;
pub type CFArrayRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFBooleanRef = *const c_void;
pub type CFRunLoopRef = *mut c_void;
pub type CFRunLoopSourceRef = *mut c_void;
pub type CFAllocatorRef = *const c_void;
pub type CFIndex = isize;
pub type CFStringEncoding = u32;
pub type CFNumberType = isize;

pub type CGDirectDisplayID = u32;
pub type CGDisplayChangeSummaryFlags = u32;
pub type CGError = i32;
pub type CGWindowID = u32;
pub type CGWindowListOption = u32;
pub type CGEventRef = *mut c_void;
pub type CGEventSourceRef = *const c_void;
pub type CGScrollEventUnit = u32;
pub type CGEventField = u32;
pub type CGDisplayReconfigurationCallBack = unsafe extern "C" fn(
    display: CGDirectDisplayID,
    flags: CGDisplayChangeSummaryFlags,
    user_info: *mut c_void,
);
pub type AXUIElementRef = *mut c_void;
pub type AXValueRef = *mut c_void;
pub type AXObserverRef = *mut c_void;
pub type AXError = i32;
pub type AXValueType = u32;
pub type AXObserverCallback = unsafe extern "C" fn(
    observer: AXObserverRef,
    element: AXUIElementRef,
    notification: CFStringRef,
    refcon: *mut c_void,
);

pub const kCFStringEncodingUTF8: CFStringEncoding = 0x0800_0100;
pub const kCFNumberSInt32Type: CFNumberType = 3;
pub const kCFNumberSInt64Type: CFNumberType = 4;
pub const kCFNumberFloat64Type: CFNumberType = 6;

pub const kCGWindowListOptionAll: CGWindowListOption = 0;
pub const kCGWindowListOptionOnScreenOnly: CGWindowListOption = 1 << 0;
pub const kCGWindowListOptionIncludingWindow: CGWindowListOption = 1 << 3;
pub const kCGWindowListExcludeDesktopElements: CGWindowListOption = 1 << 4;
pub const kCGDisplayBeginConfigurationFlag: CGDisplayChangeSummaryFlags = 1 << 0;
pub const kCGScrollEventUnitLine: CGScrollEventUnit = 1;
pub const kCGEventSourceUserData: CGEventField = 42;
pub const PANESET_SYNC_SCROLL_EVENT_MAGIC: i64 = 0x5053_4554_5343_524C;

pub const kAXErrorSuccess: AXError = 0;
pub const kAXValueCGPointType: AXValueType = 1;
pub const kAXValueCGSizeType: AXValueType = 2;
pub const AX_MESSAGING_TIMEOUT_SECS: f32 = 0.15;

#[repr(C)]
pub struct ObjcSuper {
    pub receiver: *mut c_void,
    pub super_class: *mut c_void,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

#[repr(C)]
pub struct CFRunLoopSourceContext {
    pub version: CFIndex,
    pub info: *mut c_void,
    pub retain: Option<extern "C" fn(*const c_void) -> *const c_void>,
    pub release: Option<extern "C" fn(*const c_void)>,
    pub copy_description: Option<extern "C" fn(*const c_void) -> CFStringRef>,
    pub equal: Option<extern "C" fn(*const c_void, *const c_void) -> u8>,
    pub hash: Option<extern "C" fn(*const c_void) -> usize>,
    pub schedule: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    pub cancel: Option<extern "C" fn(*mut c_void, CFRunLoopRef, CFStringRef)>,
    pub perform: Option<extern "C" fn(*mut c_void)>,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    pub static kCFRunLoopDefaultMode: CFStringRef;
    pub static kCFBooleanTrue: CFBooleanRef;
    pub static kCFBooleanFalse: CFBooleanRef;

    pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFGetTypeID(cf: CFTypeRef) -> usize;
    pub fn CFBooleanGetTypeID() -> usize;
    pub fn CFNumberGetTypeID() -> usize;
    pub fn CFStringGetTypeID() -> usize;
    pub fn CFArrayGetTypeID() -> usize;
    pub fn CFBooleanGetValue(boolean: CFBooleanRef) -> u8;
    pub fn CFArrayGetCount(array: CFArrayRef) -> CFIndex;
    pub fn CFArrayGetValueAtIndex(array: CFArrayRef, idx: CFIndex) -> *const c_void;
    pub fn CFDictionaryGetValue(dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
    pub fn CFStringCreateWithBytes(
        alloc: CFAllocatorRef,
        bytes: *const u8,
        num_bytes: CFIndex,
        encoding: CFStringEncoding,
        is_external_representation: u8,
    ) -> CFStringRef;
    pub fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: CFStringEncoding,
    ) -> u8;
    pub fn CFStringGetLength(the_string: CFStringRef) -> CFIndex;
    pub fn CFStringGetMaximumSizeForEncoding(
        length: CFIndex,
        encoding: CFStringEncoding,
    ) -> CFIndex;
    pub fn CFNumberGetValue(
        number: CFNumberRef,
        the_type: CFNumberType,
        value_ptr: *mut c_void,
    ) -> u8;
    pub fn CFRunLoopGetCurrent() -> CFRunLoopRef;
    pub fn CFRunLoopRun();
    pub fn CFRunLoopRunInMode(
        mode: CFStringRef,
        seconds: f64,
        return_after_source_handled: u8,
    ) -> i32;
    pub fn CFRunLoopStop(rl: CFRunLoopRef);
    pub fn CFRunLoopWakeUp(rl: CFRunLoopRef);
    pub fn CFRunLoopSourceCreate(
        allocator: CFAllocatorRef,
        order: CFIndex,
        context: *mut CFRunLoopSourceContext,
    ) -> CFRunLoopSourceRef;
    pub fn CFRunLoopSourceSignal(source: CFRunLoopSourceRef);
    pub fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
    pub fn CFRunLoopRemoveSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
}

#[link(name = "objc", kind = "dylib")]
unsafe extern "C" {
    pub fn objc_getClass(name: *const c_char) -> *mut c_void;
    pub fn objc_allocateClassPair(
        superclass: *mut c_void,
        name: *const c_char,
        extra_bytes: usize,
    ) -> *mut c_void;
    pub fn objc_registerClassPair(cls: *mut c_void);
    pub fn class_addMethod(
        cls: *mut c_void,
        name: *mut c_void,
        imp: *const c_void,
        types: *const c_char,
    ) -> i8;
    pub fn class_addIvar(
        cls: *mut c_void,
        name: *const c_char,
        size: usize,
        alignment: u8,
        types: *const c_char,
    ) -> i8;
    pub fn class_getInstanceVariable(cls: *mut c_void, name: *const c_char) -> *mut c_void;
    pub fn ivar_getOffset(ivar: *mut c_void) -> isize;
    pub fn sel_registerName(name: *const c_char) -> *mut c_void;
    pub fn objc_msgSend();
    pub fn objc_msgSendSuper();
    #[cfg(target_arch = "x86_64")]
    pub fn objc_msgSend_stret();
    pub fn objc_autoreleasePoolPush() -> *mut c_void;
    pub fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    pub fn CGMainDisplayID() -> CGDirectDisplayID;
    pub fn CGGetActiveDisplayList(
        max_displays: u32,
        active_displays: *mut CGDirectDisplayID,
        display_count: *mut u32,
    ) -> CGError;
    pub fn CGDisplayBounds(display: CGDirectDisplayID) -> CGRect;
    pub fn CGDisplayCopyDisplayMode(display: CGDirectDisplayID) -> CFTypeRef;
    pub fn CGDisplayModeGetPixelWidth(mode: CFTypeRef) -> usize;
    pub fn CGDisplayModeGetWidth(mode: CFTypeRef) -> usize;
    pub fn CGWindowListCopyWindowInfo(
        option: CGWindowListOption,
        relative_to_window: CGWindowID,
    ) -> CFArrayRef;
    pub fn CGRectMakeWithDictionaryRepresentation(dict: CFDictionaryRef, rect: *mut CGRect) -> u8;
    pub fn CGDisplayRegisterReconfigurationCallback(
        callback: CGDisplayReconfigurationCallBack,
        user_info: *mut c_void,
    ) -> CGError;
    pub fn CGDisplayRemoveReconfigurationCallback(
        callback: CGDisplayReconfigurationCallBack,
        user_info: *mut c_void,
    ) -> CGError;
    pub fn CGEventCreate(source: CGEventSourceRef) -> CGEventRef;
    pub fn CGEventGetLocation(event: CGEventRef) -> CGPoint;
    pub fn CGEventCreateScrollWheelEvent2(
        source: CGEventSourceRef,
        units: CGScrollEventUnit,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> CGEventRef;
    pub fn CGEventSetLocation(event: CGEventRef, location: CGPoint);
    pub fn CGEventSetIntegerValueField(event: CGEventRef, field: CGEventField, value: i64);
    pub fn CGEventGetIntegerValueField(event: CGEventRef, field: CGEventField) -> i64;
    pub fn CGEventPostToPid(pid: i32, event: CGEventRef);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    pub fn AXIsProcessTrusted() -> u8;
    pub fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    pub fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    pub fn AXUIElementSetMessagingTimeout(
        element: AXUIElementRef,
        timeout_in_seconds: f32,
    ) -> AXError;
    pub fn AXUIElementIsAttributeSettable(
        element: AXUIElementRef,
        attribute: CFStringRef,
        settable: *mut u8,
    ) -> AXError;
    pub fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    pub fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    pub fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> AXError;
    pub fn AXValueCreate(the_type: AXValueType, value_ptr: *const c_void) -> AXValueRef;
    pub fn AXValueGetValue(value: AXValueRef, the_type: AXValueType, value_ptr: *mut c_void) -> u8;
    pub fn _AXUIElementGetWindow(
        element: AXUIElementRef,
        out_window_id: *mut CGWindowID,
    ) -> AXError;
    pub fn AXObserverCreate(
        application: i32,
        callback: AXObserverCallback,
        out_observer: *mut AXObserverRef,
    ) -> AXError;
    pub fn AXObserverAddNotification(
        observer: AXObserverRef,
        element: AXUIElementRef,
        notification: CFStringRef,
        refcon: *mut c_void,
    ) -> AXError;
    pub fn AXObserverRemoveNotification(
        observer: AXObserverRef,
        element: AXUIElementRef,
        notification: CFStringRef,
    ) -> AXError;
    pub fn AXObserverGetRunLoopSource(observer: AXObserverRef) -> CFRunLoopSourceRef;
}

/// RAII wrapper around owned CoreFoundation / AX objects so `CFRelease` is always called.
pub struct CfOwned {
    ptr: NonNull<c_void>,
}

impl CfOwned {
    pub unsafe fn from_raw(ptr: *const c_void) -> Option<Self> {
        NonNull::new(ptr as *mut c_void).map(|ptr| Self { ptr })
    }

    pub fn as_ptr(&self) -> *const c_void {
        self.ptr.as_ptr() as *const c_void
    }

    pub fn as_mut_ptr(&self) -> *mut c_void {
        self.ptr.as_ptr()
    }
}

impl Drop for CfOwned {
    fn drop(&mut self) {
        unsafe {
            CFRelease(self.ptr.as_ptr() as CFTypeRef);
        }
    }
}

pub fn cf_string(s: &str) -> Option<CfOwned> {
    unsafe {
        let ptr = CFStringCreateWithBytes(
            ptr::null(),
            s.as_ptr(),
            s.len() as CFIndex,
            kCFStringEncodingUTF8,
            0,
        );
        CfOwned::from_raw(ptr)
    }
}

pub unsafe fn cf_string_to_rust(cf: CFStringRef) -> Option<String> {
    if cf.is_null() {
        return None;
    }
    let len = unsafe { CFStringGetLength(cf) };
    if len <= 0 {
        return Some(String::new());
    }
    let max = unsafe { CFStringGetMaximumSizeForEncoding(len, kCFStringEncodingUTF8) } + 1;
    let mut buf = vec![0u8; max as usize];
    let ok = unsafe {
        CFStringGetCString(
            cf,
            buf.as_mut_ptr() as *mut c_char,
            max,
            kCFStringEncodingUTF8,
        )
    };
    if ok == 0 {
        return None;
    }
    let cstr = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) };
    Some(cstr.to_string_lossy().into_owned())
}

pub unsafe fn dict_get_i64(dict: CFDictionaryRef, key: &str) -> Option<i64> {
    let cf_key = cf_string(key)?;
    let val = unsafe { CFDictionaryGetValue(dict, cf_key.as_ptr()) };
    if val.is_null() || unsafe { CFGetTypeID(val) != CFNumberGetTypeID() } {
        return None;
    }
    let mut out: i64 = 0;
    let ok = unsafe {
        CFNumberGetValue(
            val as CFNumberRef,
            kCFNumberSInt64Type,
            (&mut out as *mut i64).cast::<c_void>(),
        )
    };
    (ok != 0).then_some(out)
}

pub unsafe fn dict_get_f64(dict: CFDictionaryRef, key: &str) -> Option<f64> {
    let cf_key = cf_string(key)?;
    let val = unsafe { CFDictionaryGetValue(dict, cf_key.as_ptr()) };
    if val.is_null() {
        return None;
    }
    if unsafe { CFGetTypeID(val) == CFBooleanGetTypeID() } {
        return Some(if unsafe { CFBooleanGetValue(val as CFBooleanRef) } != 0 {
            1.0
        } else {
            0.0
        });
    }
    if unsafe { CFGetTypeID(val) != CFNumberGetTypeID() } {
        return None;
    }
    let mut out: f64 = 0.0;
    let ok = unsafe {
        CFNumberGetValue(
            val as CFNumberRef,
            kCFNumberFloat64Type,
            (&mut out as *mut f64).cast::<c_void>(),
        )
    };
    (ok != 0).then_some(out)
}

pub unsafe fn dict_get_bool(dict: CFDictionaryRef, key: &str) -> Option<bool> {
    let cf_key = cf_string(key)?;
    let val = unsafe { CFDictionaryGetValue(dict, cf_key.as_ptr()) };
    if val.is_null() {
        return None;
    }
    if unsafe { CFGetTypeID(val) == CFBooleanGetTypeID() } {
        return Some(unsafe { CFBooleanGetValue(val as CFBooleanRef) } != 0);
    }
    if unsafe { CFGetTypeID(val) == CFNumberGetTypeID() } {
        let mut out: i64 = 0;
        let ok = unsafe {
            CFNumberGetValue(
                val as CFNumberRef,
                kCFNumberSInt64Type,
                (&mut out as *mut i64).cast::<c_void>(),
            )
        };
        return (ok != 0).then_some(out != 0);
    }
    None
}

pub unsafe fn dict_get_string(dict: CFDictionaryRef, key: &str) -> Option<String> {
    let cf_key = cf_string(key)?;
    let val = unsafe { CFDictionaryGetValue(dict, cf_key.as_ptr()) };
    if val.is_null() || unsafe { CFGetTypeID(val) != CFStringGetTypeID() } {
        return None;
    }
    unsafe { cf_string_to_rust(val as CFStringRef) }
}

pub unsafe fn dict_get_rect(dict: CFDictionaryRef, key: &str) -> Option<CGRect> {
    let cf_key = cf_string(key)?;
    let val = unsafe { CFDictionaryGetValue(dict, cf_key.as_ptr()) };
    if val.is_null() {
        return None;
    }
    let mut rect = CGRect::default();
    let ok = unsafe { CGRectMakeWithDictionaryRepresentation(val as CFDictionaryRef, &mut rect) };
    (ok != 0).then_some(rect)
}

pub fn is_accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

pub fn cursor_location() -> Option<CGPoint> {
    let raw = unsafe { CGEventCreate(ptr::null()) };
    let owned = unsafe { CfOwned::from_raw(raw) }?;
    Some(unsafe { CGEventGetLocation(owned.as_mut_ptr()) })
}

pub fn ax_create_application(pid: i32) -> Option<CfOwned> {
    let raw = unsafe { AXUIElementCreateApplication(pid) };
    let owned = unsafe { CfOwned::from_raw(raw) }?;
    // 防止无响应的外部应用按默认 6 秒超时阻塞守护进程
    let _ =
        unsafe { AXUIElementSetMessagingTimeout(owned.as_mut_ptr(), AX_MESSAGING_TIMEOUT_SECS) };
    Some(owned)
}

pub fn ax_create_system_wide() -> Option<CfOwned> {
    let raw = unsafe { AXUIElementCreateSystemWide() };
    let owned = unsafe { CfOwned::from_raw(raw) }?;
    let _ =
        unsafe { AXUIElementSetMessagingTimeout(owned.as_mut_ptr(), AX_MESSAGING_TIMEOUT_SECS) };
    Some(owned)
}

pub fn ax_copy_attr(element: AXUIElementRef, attr: &str) -> Option<CfOwned> {
    let cf_attr = cf_string(attr)?;
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element, cf_attr.as_ptr(), &mut out) };
    if err != kAXErrorSuccess || out.is_null() {
        return None;
    }
    unsafe { CfOwned::from_raw(out) }
}

pub fn ax_copy_string(element: AXUIElementRef, attr: &str) -> Option<String> {
    let val = ax_copy_attr(element, attr)?;
    if unsafe { CFGetTypeID(val.as_ptr()) != CFStringGetTypeID() } {
        return None;
    }
    unsafe { cf_string_to_rust(val.as_ptr()) }
}

pub fn ax_copy_bool(element: AXUIElementRef, attr: &str) -> Option<bool> {
    let val = ax_copy_attr(element, attr)?;
    if unsafe { CFGetTypeID(val.as_ptr()) != CFBooleanGetTypeID() } {
        return None;
    }
    Some(unsafe { CFBooleanGetValue(val.as_ptr()) != 0 })
}

pub fn ax_is_attribute_settable(element: AXUIElementRef, attr: &str) -> bool {
    let Some(cf_attr) = cf_string(attr) else {
        return false;
    };
    let mut settable: u8 = 0;
    let err = unsafe { AXUIElementIsAttributeSettable(element, cf_attr.as_ptr(), &mut settable) };
    err == kAXErrorSuccess && settable != 0
}

pub fn ax_get_point(element: AXUIElementRef, attr: &str) -> Option<CGPoint> {
    let val = ax_copy_attr(element, attr)?;
    let mut pt = CGPoint::default();
    let ok = unsafe {
        AXValueGetValue(
            val.as_mut_ptr(),
            kAXValueCGPointType,
            (&mut pt as *mut CGPoint).cast::<c_void>(),
        )
    };
    (ok != 0).then_some(pt)
}

pub fn ax_get_size(element: AXUIElementRef, attr: &str) -> Option<CGSize> {
    let val = ax_copy_attr(element, attr)?;
    let mut sz = CGSize::default();
    let ok = unsafe {
        AXValueGetValue(
            val.as_mut_ptr(),
            kAXValueCGSizeType,
            (&mut sz as *mut CGSize).cast::<c_void>(),
        )
    };
    (ok != 0).then_some(sz)
}

pub fn ax_set_point(element: AXUIElementRef, attr: &str, x: f64, y: f64) -> AXError {
    let Some(cf_attr) = cf_string(attr) else {
        return -1;
    };
    let pt = CGPoint { x, y };
    let val = unsafe {
        AXValueCreate(
            kAXValueCGPointType,
            (&pt as *const CGPoint).cast::<c_void>(),
        )
    };
    let Some(owned) = (unsafe { CfOwned::from_raw(val) }) else {
        return -1;
    };
    unsafe { AXUIElementSetAttributeValue(element, cf_attr.as_ptr(), owned.as_ptr()) }
}

pub fn ax_set_size(element: AXUIElementRef, attr: &str, w: f64, h: f64) -> AXError {
    let Some(cf_attr) = cf_string(attr) else {
        return -1;
    };
    let sz = CGSize {
        width: w,
        height: h,
    };
    let val = unsafe { AXValueCreate(kAXValueCGSizeType, (&sz as *const CGSize).cast::<c_void>()) };
    let Some(owned) = (unsafe { CfOwned::from_raw(val) }) else {
        return -1;
    };
    unsafe { AXUIElementSetAttributeValue(element, cf_attr.as_ptr(), owned.as_ptr()) }
}

pub fn ax_set_bool(element: AXUIElementRef, attr: &str, value: bool) -> AXError {
    let Some(cf_attr) = cf_string(attr) else {
        return -1;
    };
    let cf_val = unsafe {
        if value {
            kCFBooleanTrue
        } else {
            kCFBooleanFalse
        }
    };
    unsafe { AXUIElementSetAttributeValue(element, cf_attr.as_ptr(), cf_val) }
}

pub fn ax_get_window_id(element: AXUIElementRef) -> Option<CGWindowID> {
    let mut id: CGWindowID = 0;
    let err = unsafe { _AXUIElementGetWindow(element, &mut id) };
    (err == kAXErrorSuccess && id != 0).then_some(id)
}

pub fn ax_perform_action(element: AXUIElementRef, action: &str) -> AXError {
    let Some(cf_action) = cf_string(action) else {
        return -1;
    };
    unsafe { AXUIElementPerformAction(element, cf_action.as_ptr()) }
}

pub fn pid_start_ticks(pid: u32) -> i64 {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as c_int;
    let rc = unsafe {
        libc::proc_pidinfo(
            pid as c_int,
            libc::PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut libc::proc_bsdinfo).cast::<c_void>(),
            size,
        )
    };
    if rc <= 0 {
        return 0;
    }
    (info.pbi_start_tvsec as i64)
        .saturating_mul(1_000_000)
        .saturating_add(info.pbi_start_tvusec as i64)
}

unsafe fn objc_send_rect(obj: *mut c_void, sel: *mut c_void) -> CGRect {
    #[cfg(target_arch = "aarch64")]
    {
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> CGRect =
            unsafe { std::mem::transmute(objc_msgSend as *const c_void) };
        unsafe { f(obj, sel) }
    }
    #[cfg(target_arch = "x86_64")]
    {
        let mut out = CGRect::default();
        let f: unsafe extern "C" fn(*mut CGRect, *mut c_void, *mut c_void) =
            unsafe { std::mem::transmute(objc_msgSend_stret as *const c_void) };
        unsafe { f(&mut out, obj, sel) };
        out
    }
}

/// Queries real macOS usable work areas (`NSScreen.visibleFrame`) mapped by `CGDirectDisplayID`,
/// converted from AppKit bottom-left coordinates into CoreGraphics top-left coordinates.
pub fn nsscreen_visible_frames() -> Vec<(CGDirectDisplayID, CGRect)> {
    let pool = unsafe { objc_autoreleasePoolPush() };
    let mut result = Vec::new();
    unsafe {
        let ns_screen_cls = objc_getClass(c"NSScreen".as_ptr());
        if !ns_screen_cls.is_null() {
            let send_id: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let send_usize: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize =
                std::mem::transmute(objc_msgSend as *const c_void);
            let send_obj_at: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let send_obj_key: unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *const c_void,
            ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const c_void);
            let send_u32: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32 =
                std::mem::transmute(objc_msgSend as *const c_void);

            let screens = send_id(ns_screen_cls, sel_registerName(c"screens".as_ptr()));
            if !screens.is_null() {
                let count = send_usize(screens, sel_registerName(c"count".as_ptr()));
                if count > 0 {
                    let sel_obj_at = sel_registerName(c"objectAtIndex:".as_ptr());
                    let sel_frame = sel_registerName(c"frame".as_ptr());
                    let sel_visible = sel_registerName(c"visibleFrame".as_ptr());
                    let sel_desc = sel_registerName(c"deviceDescription".as_ptr());
                    let sel_obj_for_key = sel_registerName(c"objectForKey:".as_ptr());
                    let sel_u32 = sel_registerName(c"unsignedIntValue".as_ptr());

                    let primary_screen = send_obj_at(screens, sel_obj_at, 0);
                    let primary_frame = objc_send_rect(primary_screen, sel_frame);
                    let primary_height = primary_frame.size.height;

                    if let Some(key) = cf_string("NSScreenNumber") {
                        for idx in 0..count {
                            let screen = send_obj_at(screens, sel_obj_at, idx);
                            if screen.is_null() {
                                continue;
                            }
                            let desc = send_id(screen, sel_desc);
                            if desc.is_null() {
                                continue;
                            }
                            let num = send_obj_key(desc, sel_obj_for_key, key.as_ptr());
                            if num.is_null() {
                                continue;
                            }
                            let display_id = send_u32(num, sel_u32);
                            let vis = objc_send_rect(screen, sel_visible);
                            let cg_y = primary_height - (vis.origin.y + vis.size.height);
                            result.push((
                                display_id,
                                CGRect {
                                    origin: CGPoint {
                                        x: vis.origin.x,
                                        y: cg_y,
                                    },
                                    size: vis.size,
                                },
                            ));
                        }
                    }
                }
            }
        }
        objc_autoreleasePoolPop(pool);
    }
    result
}
