//! Small Linux SDL2/FreeType boundary. All native handles are owned here.
//! Public drawing/event APIs expose no pointers; game logic is entirely safe Rust.
use std::{
    collections::VecDeque,
    ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_ulong, c_void},
    marker::PhantomData,
    ptr::{self, NonNull},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Copy, Debug)]
pub struct Color(pub u8, pub u8, pub u8);
#[repr(C)]
struct Rect {
    x: c_int,
    y: c_int,
    w: c_int,
    h: c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Keysym {
    scancode: i32,
    sym: i32,
    modifiers: u16,
    unused: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct KeyboardEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    state: u8,
    repeat: u8,
    padding: [u8; 2],
    keysym: Keysym,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct WindowEvent {
    kind: u32,
    timestamp: u32,
    window_id: u32,
    event: u8,
    padding: [u8; 3],
    data1: i32,
    data2: i32,
}
/// `SDL_ControllerAxisEvent`.
#[repr(C)]
#[derive(Clone, Copy)]
struct ControllerAxisEvent {
    kind: u32,
    timestamp: u32,
    which: i32,
    axis: u8,
    padding: [u8; 3],
    value: i16,
    padding4: u16,
}
/// `SDL_ControllerButtonEvent`.
#[repr(C)]
#[derive(Clone, Copy)]
struct ControllerButtonEvent {
    kind: u32,
    timestamp: u32,
    which: i32,
    button: u8,
    state: u8,
    padding: [u8; 2],
}
/// `SDL_ControllerDeviceEvent`: a device index when added, an instance ID
/// when removed.
#[repr(C)]
#[derive(Clone, Copy)]
struct ControllerDeviceEvent {
    kind: u32,
    timestamp: u32,
    which: i32,
}
#[repr(C)]
union SdlEvent {
    kind: u32,
    key: KeyboardEvent,
    window: WindowEvent,
    caxis: ControllerAxisEvent,
    cbutton: ControllerButtonEvent,
    cdevice: ControllerDeviceEvent,
    padding: [u64; 7],
}
#[link(name = "SDL2")]
unsafe extern "C" {
    fn SDL_Init(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindow(
        title: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        flags: u32,
    ) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_RenderSetLogicalSize(renderer: *mut c_void, w: c_int, h: c_int) -> c_int;
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const Rect) -> c_int;
    fn SDL_RenderDrawRect(renderer: *mut c_void, rect: *const Rect) -> c_int;
    fn SDL_RenderDrawPoint(renderer: *mut c_void, x: c_int, y: c_int) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut SdlEvent) -> c_int;
    fn SDL_IsGameController(joystick_index: c_int) -> c_int;
    fn SDL_GameControllerOpen(joystick_index: c_int) -> *mut c_void;
    fn SDL_GameControllerClose(controller: *mut c_void);
    fn SDL_GameControllerGetJoystick(controller: *mut c_void) -> *mut c_void;
    fn SDL_JoystickInstanceID(joystick: *mut c_void) -> i32;
    fn SDL_GetWindowFlags(window: *mut c_void) -> u32;
    fn SDL_SetWindowFullscreen(window: *mut c_void, flags: u32) -> c_int;
    fn SDL_RenderSetIntegerScale(renderer: *mut c_void, enable: c_int) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_RenderReadPixels(
        renderer: *mut c_void,
        rect: *const Rect,
        format: u32,
        pixels: *mut c_void,
        pitch: c_int,
    ) -> c_int;
}
// Public FreeType ABI prefixes from freetype.h/ftimage.h. Private trailing fields
// are never accessed, allocated, copied, or freed by Rust.
#[repr(C)]
struct Generic {
    data: *mut c_void,
    finalizer: Option<unsafe extern "C" fn(*mut c_void)>,
}
#[repr(C)]
struct FtFacePrefix {
    num_faces: c_long,
    face_index: c_long,
    face_flags: c_long,
    style_flags: c_long,
    num_glyphs: c_long,
    family_name: *mut c_char,
    style_name: *mut c_char,
    num_fixed_sizes: c_int,
    available_sizes: *mut c_void,
    num_charmaps: c_int,
    charmaps: *mut c_void,
    generic: Generic,
    bbox: [c_long; 4],
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    height: i16,
    max_advance_width: i16,
    max_advance_height: i16,
    underline_position: i16,
    underline_thickness: i16,
    glyph: *mut FtGlyphPrefix,
}
#[repr(C)]
struct Bitmap {
    rows: c_uint,
    width: c_uint,
    pitch: c_int,
    buffer: *mut u8,
    num_grays: u16,
    pixel_mode: u8,
    palette_mode: u8,
    palette: *mut c_void,
}
#[repr(C)]
struct FtGlyphPrefix {
    library: *mut c_void,
    face: *mut c_void,
    next: *mut c_void,
    glyph_index: c_uint,
    generic: Generic,
    metrics: [c_long; 8],
    linear_hori_advance: c_long,
    linear_vert_advance: c_long,
    advance: [c_long; 2],
    format: c_uint,
    bitmap: Bitmap,
    bitmap_left: c_int,
    bitmap_top: c_int,
}
#[link(name = "freetype")]
unsafe extern "C" {
    fn FT_Init_FreeType(library: *mut *mut c_void) -> c_int;
    fn FT_Done_FreeType(library: *mut c_void) -> c_int;
    fn FT_New_Face(
        library: *mut c_void,
        path: *const c_char,
        index: c_long,
        face: *mut *mut FtFacePrefix,
    ) -> c_int;
    fn FT_Done_Face(face: *mut FtFacePrefix) -> c_int;
    fn FT_Set_Pixel_Sizes(face: *mut FtFacePrefix, width: c_uint, height: c_uint) -> c_int;
    fn FT_Load_Char(face: *mut FtFacePrefix, ch: c_ulong, flags: i32) -> c_int;
}
#[derive(Default)]
struct Glyph {
    advance: i32,
    points: Vec<(i32, i32)>,
}
struct NativeFont {
    library: *mut c_void,
    face: *mut FtFacePrefix,
}
impl Drop for NativeFont {
    fn drop(&mut self) {
        // SAFETY: FreeType created these handles; each is destroyed once, face first.
        unsafe {
            if !self.face.is_null() {
                FT_Done_Face(self.face);
            }
            if !self.library.is_null() {
                FT_Done_FreeType(self.library);
            }
        }
    }
}
fn load_font() -> Result<Vec<Glyph>, String> {
    let mut native = NativeFont {
        library: ptr::null_mut(),
        face: ptr::null_mut(),
    };
    // SAFETY: the output pointer is writable and initialized to null for cleanup.
    if unsafe { FT_Init_FreeType(&mut native.library) } != 0 {
        return Err("FreeType initialization failed".into());
    }
    for path in [
        "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
    ] {
        let path = CString::new(path).unwrap();
        let mut face = ptr::null_mut();
        // SAFETY: library is alive and path is a valid C string for this call.
        if unsafe { FT_New_Face(native.library, path.as_ptr(), 0, &mut face) } == 0 {
            native.face = face;
            break;
        }
    }
    if native.face.is_null() {
        return Err("Install a system monospace font (for example ttf-dejavu)".into());
    }
    // SAFETY: face is owned by native for this scope; bitmap pointers are copied
    // into owned point lists before the next FT_Load_Char invalidates them.
    unsafe {
        if FT_Set_Pixel_Sizes(native.face, 0, 8) != 0 {
            return Err("Cannot set font size".into());
        }
        let mut glyphs: Vec<Glyph> = (0..128).map(|_| Glyph::default()).collect();
        for ch in 32..127u8 {
            if FT_Load_Char(native.face, ch.into(), 4) != 0 {
                continue;
            }
            let slot = (*native.face).glyph;
            if slot.is_null() {
                continue;
            }
            let slot = &*slot;
            let bitmap = &slot.bitmap;
            let mut points = vec![];
            if bitmap.pixel_mode == 2 && !bitmap.buffer.is_null() {
                for row in 0..bitmap.rows {
                    for col in 0..bitmap.width {
                        if *bitmap
                            .buffer
                            .offset(row as isize * bitmap.pitch as isize + col as isize)
                            > 48
                        {
                            points.push((
                                slot.bitmap_left + col as i32,
                                -slot.bitmap_top + row as i32,
                            ));
                        }
                    }
                }
            }
            glyphs[ch as usize] = Glyph {
                advance: (slot.advance[0] >> 6) as i32,
                points,
            };
        }
        Ok(glyphs)
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Quit,
    Key(i32),
    KeyUp(i32),
    FocusLost,
    Other,
}
static SDL_ACTIVE: AtomicBool = AtomicBool::new(false);
struct Session;
impl Session {
    fn acquire() -> Result<Self, String> {
        SDL_ACTIVE
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| "Only one SDL platform may be active".into())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: Session exclusively owns SDL initialization, including error paths.
        unsafe {
            SDL_Quit();
        }
        SDL_ACTIVE.store(false, Ordering::Release);
    }
}
/// The key a game controller button stands for, so the game sees one input
/// path. SDL names the buttons by position (A is the bottom face button):
/// A confirms (Z), B backs out (X), Start opens the field menu (Tab, which is
/// also the naming screen's END), Select the floor overview (M), and the
/// shoulders the port's party (P) and bag (I) shortcuts.
pub fn controller_button_key(button: u8) -> Option<i32> {
    Some(match button {
        0 => b'z' as i32,
        1 => b'x' as i32,
        4 => b'm' as i32,
        6 => 9,
        9 => b'p' as i32,
        10 => b'i' as i32,
        11 => crate::input::UP,
        12 => crate::input::DOWN,
        13 => crate::input::LEFT,
        14 => crate::input::RIGHT,
        _ => return None,
    })
}
/// The left stick as a D-pad. `held` is the axis' current direction (-1, 0
/// or 1); a direction presses past half travel and releases below a quarter,
/// so a resting stick does not chatter. Returns the new direction and the
/// key events for the change.
pub fn stick_direction(axis: u8, held: i8, value: i16) -> (i8, Vec<Event>) {
    let (negative, positive) = match axis {
        0 => (crate::input::LEFT, crate::input::RIGHT),
        1 => (crate::input::UP, crate::input::DOWN),
        _ => return (held, vec![]),
    };
    let value = i32::from(value);
    let next = if value >= 16_384 {
        1
    } else if value <= -16_384 {
        -1
    } else if value.abs() < 8_192 {
        0
    } else {
        held
    };
    let key = |direction: i8| if direction < 0 { negative } else { positive };
    let mut events = vec![];
    if next != held {
        if held != 0 {
            events.push(Event::KeyUp(key(held)));
        }
        if next != 0 {
            events.push(Event::Key(key(next)));
        }
    }
    (next, events)
}
pub const F11: i32 = 1_073_741_892;
pub struct Platform {
    window: NonNull<c_void>,
    renderer: NonNull<c_void>,
    glyphs: Vec<Glyph>,
    /// Open controllers by joystick instance ID.
    controllers: Vec<(i32, NonNull<c_void>)>,
    /// Left stick direction per axis, see `stick_direction`.
    stick: [i8; 2],
    pending: VecDeque<Event>,
    _main_thread: PhantomData<Rc<()>>,
    _session: Session,
}
fn error() -> String {
    // SAFETY: SDL_GetError returns a static, null-terminated string.
    unsafe {
        CStr::from_ptr(SDL_GetError())
            .to_string_lossy()
            .into_owned()
    }
}
impl Platform {
    pub fn new() -> Result<Self, String> {
        let session = Session::acquire()?;
        let glyphs = load_font()?;
        // SAFETY: SDL is initialized and used on the main thread. Handles are
        // checked for null; all error paths release their acquired resources.
        unsafe {
            if SDL_Init(0x20 | 0x2000) != 0 {
                return Err(error());
            }
            let title = c"Dragon Warrior Monsters — Native Rust Port";
            let Some(window) = NonNull::new(SDL_CreateWindow(
                title.as_ptr(),
                0x2fff0000,
                0x2fff0000,
                640,
                576,
                0x20 | 0x2000,
            )) else {
                let e = error();
                return Err(e);
            };
            let mut renderer = SDL_CreateRenderer(window.as_ptr(), -1, 2 | 4);
            if renderer.is_null() {
                renderer = SDL_CreateRenderer(window.as_ptr(), -1, 1);
            }
            let Some(renderer) = NonNull::new(renderer) else {
                let e = error();
                SDL_DestroyWindow(window.as_ptr());
                return Err(e);
            };
            if SDL_RenderSetLogicalSize(renderer.as_ptr(), 160, 144) != 0 {
                let e = error();
                SDL_DestroyRenderer(renderer.as_ptr());
                SDL_DestroyWindow(window.as_ptr());
                return Err(e);
            }
            // Whole-pixel scaling keeps the tiles even in any window size;
            // failure only leaves SDL's default stretching.
            SDL_RenderSetIntegerScale(renderer.as_ptr(), 1);
            Ok(Self {
                window,
                renderer,
                glyphs,
                controllers: vec![],
                stick: [0; 2],
                pending: VecDeque::new(),
                _main_thread: PhantomData,
                _session: session,
            })
        }
    }
    pub fn poll_event(&mut self) -> Option<Event> {
        if let Some(event) = self.pending.pop_front() {
            return Some(event);
        }
        let mut event = std::mem::MaybeUninit::<SdlEvent>::uninit();
        // SAFETY: SDL writes a full active event variant into correctly sized,
        // aligned storage. Only the variant selected by its type tag is read.
        unsafe {
            if SDL_PollEvent(event.as_mut_ptr()) == 0 {
                return None;
            }
            let event = event.assume_init();
            Some(match event.kind {
                0x100 => Event::Quit,
                0x300 if event.key.repeat == 0 => Event::Key(event.key.keysym.sym),
                0x301 => Event::KeyUp(event.key.keysym.sym),
                // SDL_WINDOWEVENT_FOCUS_LOST: clear held input when tabbing away.
                0x200 if event.window.event == 13 => Event::FocusLost,
                0x650 => {
                    let axis = event.caxis.axis;
                    if let Some(held) = self.stick.get_mut(usize::from(axis)) {
                        let (next, events) = stick_direction(axis, *held, event.caxis.value);
                        *held = next;
                        self.pending.extend(events);
                    }
                    self.pending.pop_front().unwrap_or(Event::Other)
                }
                0x651 | 0x652 => match controller_button_key(event.cbutton.button) {
                    Some(key) if event.kind == 0x651 => Event::Key(key),
                    Some(key) => Event::KeyUp(key),
                    None => Event::Other,
                },
                // SDL reports controllers already plugged in at start-up as
                // added too.
                0x653 => {
                    self.open_controller(event.cdevice.which);
                    Event::Other
                }
                0x654 => {
                    self.close_controller(event.cdevice.which);
                    Event::FocusLost
                }
                _ => Event::Other,
            })
        }
    }
    fn open_controller(&mut self, index: c_int) {
        // SAFETY: SDL validates the device index; the handle is checked for
        // null and owned by `controllers` until closed.
        unsafe {
            if SDL_IsGameController(index) == 0 {
                return;
            }
            let Some(controller) = NonNull::new(SDL_GameControllerOpen(index)) else {
                return;
            };
            let id = SDL_JoystickInstanceID(SDL_GameControllerGetJoystick(controller.as_ptr()));
            if self.controllers.iter().any(|&(open, _)| open == id) {
                // Opening twice adds a reference; drop the extra one.
                SDL_GameControllerClose(controller.as_ptr());
            } else {
                self.controllers.push((id, controller));
            }
        }
    }
    fn close_controller(&mut self, id: i32) {
        self.controllers.retain(|&(open, controller)| {
            if open == id {
                // SAFETY: the handle was opened by `open_controller` and is
                // closed exactly once, here or in Drop.
                unsafe { SDL_GameControllerClose(controller.as_ptr()) };
            }
            open != id
        });
        self.stick = [0; 2];
    }
    /// Switches between the window and desktop-sized fullscreen.
    pub fn toggle_fullscreen(&mut self) {
        // SAFETY: the window is owned and alive; SDL reports failure by
        // return value, which leaves the current mode.
        unsafe {
            let fullscreen = SDL_GetWindowFlags(self.window.as_ptr()) & 0x1001 == 0x1001;
            SDL_SetWindowFullscreen(self.window.as_ptr(), if fullscreen { 0 } else { 0x1001 });
        }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        let rect = Rect { x, y, w, h };
        // SAFETY: renderer is owned and rect remains valid for the call.
        unsafe {
            SDL_SetRenderDrawColor(self.renderer.as_ptr(), c.0, c.1, c.2, 255);
            SDL_RenderFillRect(self.renderer.as_ptr(), &rect);
        }
    }
    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        let rect = Rect { x, y, w, h };
        // SAFETY: renderer is owned and rect remains valid for the call.
        unsafe {
            SDL_SetRenderDrawColor(self.renderer.as_ptr(), c.0, c.1, c.2, 255);
            SDL_RenderDrawRect(self.renderer.as_ptr(), &rect);
        }
    }
    pub fn text(&mut self, mut x: i32, baseline: i32, text: &str, c: Color) {
        // SAFETY: renderer is alive; glyph points are owned Rust values and SDL
        // clips coordinates to the logical render target.
        unsafe {
            SDL_SetRenderDrawColor(self.renderer.as_ptr(), c.0, c.1, c.2, 255);
            for ch in text.to_ascii_uppercase().bytes() {
                let glyph = &self.glyphs[if ch < 128 { ch as usize } else { b'?' as usize }];
                for &(dx, dy) in &glyph.points {
                    SDL_RenderDrawPoint(self.renderer.as_ptr(), x + dx, baseline + dy);
                }
                x += glyph.advance;
            }
        }
    }
    pub fn present(&mut self) {
        // SAFETY: renderer is alive and used on its creating thread.
        unsafe {
            SDL_RenderPresent(self.renderer.as_ptr());
            SDL_Delay(1);
        }
    }
    /// Read the physical framebuffer for headless rendering regression checks.
    pub fn pixels(&mut self) -> Result<Vec<u8>, String> {
        let mut data = vec![0; 640 * 576 * 4];
        let rect = Rect {
            x: 0,
            y: 0,
            w: 640,
            h: 576,
        };
        // SAFETY: data has pitch*height bytes, rect is within the original window.
        if unsafe {
            SDL_RenderReadPixels(
                self.renderer.as_ptr(),
                &rect,
                if cfg!(target_endian = "little") {
                    0x16762004
                } else {
                    0x16462004
                },
                data.as_mut_ptr().cast(),
                640 * 4,
            )
        } != 0
        {
            Err(error())
        } else {
            Ok(data)
        }
    }
}
impl Drop for Platform {
    fn drop(&mut self) {
        // SAFETY: handles are private, uniquely owned, and destroyed in dependency order.
        unsafe {
            for &(_, controller) in &self.controllers {
                SDL_GameControllerClose(controller.as_ptr());
            }
            SDL_DestroyRenderer(self.renderer.as_ptr());
            SDL_DestroyWindow(self.window.as_ptr());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    unsafe extern "C" {
        fn SDL_PushEvent(event: *mut SdlEvent) -> c_int;
    }
    #[test]
    #[ignore = "Requires SDL video; make check uses the dummy driver"]
    fn native_keyboard_repeat_and_quit_events() {
        // SDL's poll-cycle sentinel may produce an empty poll between pushes.
        fn next_event(platform: &mut Platform) -> Option<Event> {
            (0..10).find_map(|_| platform.poll_event())
        }
        let mut platform = Platform::new().unwrap();
        while platform.poll_event().is_some() {}
        let mut event = SdlEvent { padding: [0; 7] };
        event.key = KeyboardEvent {
            kind: 0x300,
            timestamp: 0,
            window_id: 0,
            state: 1,
            repeat: 0,
            padding: [0; 2],
            keysym: Keysym {
                scancode: 82,
                sym: crate::input::UP,
                modifiers: 0,
                unused: 0,
            },
        };
        // SAFETY: the complete union storage is initialized, and SDL copies it.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(
            next_event(&mut platform),
            Some(Event::Key(crate::input::UP))
        );
        event.key.repeat = 1;
        // SAFETY: the union remains valid and writable for SDL's timestamp update.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::Other));
        event.kind = 0x100;
        // SAFETY: type selects SDL's quit variant, whose remaining fields are initialized.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::Quit));
    }
    #[test]
    #[ignore = "Requires SDL video; make check uses the dummy driver"]
    fn native_controller_events() {
        fn next_event(platform: &mut Platform) -> Option<Event> {
            (0..10).find_map(|_| platform.poll_event())
        }
        let mut platform = Platform::new().unwrap();
        while platform.poll_event().is_some() {}
        let mut event = SdlEvent { padding: [0; 7] };
        event.cbutton = ControllerButtonEvent {
            kind: 0x651,
            timestamp: 0,
            which: 0,
            button: 0,
            state: 1,
            padding: [0; 2],
        };
        // SAFETY: the complete union storage is initialized, and SDL copies it.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::Key(b'z' as i32)));
        event.kind = 0x652;
        // SAFETY: as above.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::KeyUp(b'z' as i32)));
        // A stick swung from right to left releases one key and presses the
        // other, queued over two polls.
        for value in [i16::MAX, i16::MIN] {
            event.caxis = ControllerAxisEvent {
                kind: 0x650,
                timestamp: 0,
                which: 0,
                axis: 0,
                padding: [0; 3],
                value,
                padding4: 0,
            };
            // SAFETY: as above.
            assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        }
        assert_eq!(
            next_event(&mut platform),
            Some(Event::Key(crate::input::RIGHT))
        );
        assert_eq!(
            next_event(&mut platform),
            Some(Event::KeyUp(crate::input::RIGHT))
        );
        assert_eq!(
            next_event(&mut platform),
            Some(Event::Key(crate::input::LEFT))
        );
        // Removing a controller that was never opened only clears held input.
        event.cdevice = ControllerDeviceEvent {
            kind: 0x654,
            timestamp: 0,
            which: 7,
        };
        // SAFETY: as above.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::FocusLost));
        platform.toggle_fullscreen();
        platform.toggle_fullscreen();
    }
    #[test]
    fn controller_buttons_map_to_keys() {
        use crate::input::{DOWN, LEFT, RIGHT, UP};
        let key = controller_button_key;
        assert_eq!(key(0), Some(b'z' as i32));
        assert_eq!(key(1), Some(b'x' as i32));
        assert_eq!(key(6), Some(9));
        assert_eq!(
            [key(11), key(12), key(13), key(14)],
            [Some(UP), Some(DOWN), Some(LEFT), Some(RIGHT)]
        );
        // Guide and the stick clicks do nothing.
        assert_eq!([key(5), key(7), key(8)], [None; 3]);
    }
    #[test]
    fn stick_presses_and_releases_with_hysteresis() {
        use crate::input::{LEFT, RIGHT, UP};
        assert_eq!(stick_direction(0, 0, 12_000), (0, vec![]));
        assert_eq!(stick_direction(0, 0, 20_000), (1, vec![Event::Key(RIGHT)]));
        // Between a quarter and half travel the direction holds.
        assert_eq!(stick_direction(0, 1, 12_000), (1, vec![]));
        assert_eq!(stick_direction(0, 1, 4_000), (0, vec![Event::KeyUp(RIGHT)]));
        assert_eq!(
            stick_direction(0, 1, i16::MIN),
            (-1, vec![Event::KeyUp(RIGHT), Event::Key(LEFT)])
        );
        assert_eq!(stick_direction(1, 0, -30_000), (-1, vec![Event::Key(UP)]));
        assert_eq!(stick_direction(2, 0, 30_000), (0, vec![]));
    }
    #[test]
    fn abi_layout() {
        assert_eq!(std::mem::size_of::<SdlEvent>(), 56);
        assert_eq!(std::mem::size_of::<KeyboardEvent>(), 32);
        assert_eq!(std::mem::offset_of!(KeyboardEvent, keysym), 16);
        assert_eq!(std::mem::size_of::<ControllerAxisEvent>(), 20);
        assert_eq!(std::mem::offset_of!(ControllerAxisEvent, value), 16);
        assert_eq!(std::mem::size_of::<ControllerButtonEvent>(), 16);
        assert_eq!(std::mem::offset_of!(ControllerButtonEvent, button), 12);
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::offset_of!(FtFacePrefix, glyph), 152);
            assert_eq!(std::mem::offset_of!(FtGlyphPrefix, bitmap), 152);
            assert_eq!(std::mem::offset_of!(FtGlyphPrefix, bitmap_left), 192);
            assert_eq!(std::mem::size_of::<Bitmap>(), 40);
        }
    }
}

// Audio stays behind the same ownership boundary as SDL video. GBS assets
// contain only the cartridge sound driver and music banks, never game code.
#[link(name = "gme")]
unsafe extern "C" {
    fn gme_open_data(
        data: *const c_void,
        size: c_long,
        out: *mut *mut c_void,
        rate: c_int,
    ) -> *const c_char;
    fn gme_start_track(decoder: *mut c_void, index: c_int) -> *const c_char;
    fn gme_play(decoder: *mut c_void, count: c_int, samples: *mut i16) -> *const c_char;
    fn gme_delete(decoder: *mut c_void);
    fn gme_ignore_silence(decoder: *mut c_void, ignore: c_int);
    fn gme_set_autoload_playback_limit(decoder: *mut c_void, enabled: c_int);
    fn gme_enable_accuracy(decoder: *mut c_void, enabled: c_int);
    fn gme_mute_voices(decoder: *mut c_void, mask: c_int);
}
fn music_result(message: *const c_char) -> Result<(), String> {
    if message.is_null() {
        Ok(())
    } else {
        // SAFETY: libgme error strings have static lifetime and are NUL terminated.
        Err(unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned())
    }
}
pub struct SoundDecoder {
    handle: NonNull<c_void>,
    _main_thread: PhantomData<Rc<()>>,
}
impl SoundDecoder {
    pub fn new(asset: &[u8]) -> Result<Self, String> {
        let mut handle = ptr::null_mut();
        // SAFETY: libgme copies the provided bytes; the output pointer is writable.
        unsafe {
            let result = gme_open_data(
                asset.as_ptr().cast(),
                asset.len() as c_long,
                &mut handle,
                44100,
            );
            if let Err(error) = music_result(result) {
                if !handle.is_null() {
                    gme_delete(handle);
                }
                return Err(error);
            }
        }
        let handle = NonNull::new(handle).ok_or("Audio decoder returned no handle")?;
        // SAFETY: all options apply to the live, exclusively owned decoder.
        unsafe {
            gme_ignore_silence(handle.as_ptr(), 1);
            gme_set_autoload_playback_limit(handle.as_ptr(), 0);
            gme_enable_accuracy(handle.as_ptr(), 1);
        }
        Ok(Self {
            handle,
            _main_thread: PhantomData,
        })
    }
    pub fn start(&mut self, id: u8) -> Result<(), String> {
        // SAFETY: the embedded resource contains IDs 0 through 159.
        if id >= 160 {
            return Err("Sound ID outside cartridge table".into());
        }
        music_result(unsafe { gme_start_track(self.handle.as_ptr(), c_int::from(id)) })
    }
    pub fn samples(&mut self, output: &mut [i16]) -> Result<(), String> {
        if !output.len().is_multiple_of(2) || output.len() > c_int::MAX as usize {
            return Err("Invalid stereo sample buffer".into());
        }
        // SAFETY: output holds the requested number of writable i16 samples.
        music_result(unsafe {
            gme_play(
                self.handle.as_ptr(),
                output.len() as c_int,
                output.as_mut_ptr(),
            )
        })
    }
    pub fn mute(&mut self, mask: u8) {
        // SAFETY: exclusively owned decoder; only the four GB voices are selected.
        unsafe {
            gme_mute_voices(self.handle.as_ptr(), c_int::from(mask & 15));
        }
    }
}
impl Drop for SoundDecoder {
    fn drop(&mut self) {
        // SAFETY: this handle was returned by libgme and is destroyed exactly once.
        unsafe {
            gme_delete(self.handle.as_ptr());
        }
    }
}
#[repr(C)]
struct AudioSpec {
    freq: c_int,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(*mut c_void, *mut u8, c_int)>,
    userdata: *mut c_void,
}
#[link(name = "SDL2")]
unsafe extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_OpenAudioDevice(
        name: *const c_char,
        capture: c_int,
        wanted: *const AudioSpec,
        obtained: *mut AudioSpec,
        changes: c_int,
    ) -> u32;
    fn SDL_CloseAudioDevice(device: u32);
    fn SDL_PauseAudioDevice(device: u32, pause: c_int);
    fn SDL_GetQueuedAudioSize(device: u32) -> u32;
    fn SDL_QueueAudio(device: u32, data: *const c_void, length: u32) -> c_int;
    fn SDL_ClearQueuedAudio(device: u32);
}
pub struct NativeAudio {
    device: u32,
    music: SoundDecoder,
    effects: SoundDecoder,
    music_id: u8,
    effect: bool,
    effect_remaining: u32,
    /// NR50 (`$FF24`): left volume in bits 4–6, right in bits 0–2.
    volume: u8,
}
impl NativeAudio {
    pub fn new(_platform: &Platform) -> Result<Self, String> {
        use crate::data::*;
        let music = SoundDecoder::new(ROM_MUSIC_GBS)?;
        let effects = SoundDecoder::new(ROM_EFFECTS_GBS)?;
        let wanted = AudioSpec {
            freq: 44100,
            format: if cfg!(target_endian = "little") {
                0x8010
            } else {
                0x9010
            },
            channels: 2,
            silence: 0,
            samples: 512,
            padding: 0,
            size: 0,
            callback: None,
            userdata: ptr::null_mut(),
        };
        // SAFETY: SDL video has already established the main-thread session;
        // queued audio uses no Rust callback and SDL copies every sample buffer.
        let device = unsafe {
            if SDL_InitSubSystem(0x10) != 0 {
                return Err(error());
            }
            SDL_OpenAudioDevice(ptr::null(), 0, &wanted, ptr::null_mut(), 0)
        };
        if device == 0 {
            return Err(error());
        }
        // SAFETY: the returned device is valid and exclusively owned.
        unsafe {
            SDL_PauseAudioDevice(device, 0);
        }
        Ok(Self {
            device,
            music,
            effects,
            music_id: 0,
            effect: false,
            effect_remaining: 0,
            volume: 0x77,
        })
    }
    pub fn pump(&mut self, game: &mut crate::game::Game) -> Result<(), String> {
        use crate::{audio::AudioEvent, data::*};
        for event in std::mem::take(&mut game.audio_events) {
            match event {
                AudioEvent::Music(id) => {
                    self.music_id = id;
                    self.effect = false;
                    // The driver init (`$3331`) restores full volume.
                    self.volume = 0x77;
                    self.music.mute(0);
                    if id != 0 {
                        self.music.start(id)?;
                    }
                }
                AudioEvent::Sound(id) if id != 0 => {
                    self.effects.start(id)?;
                    self.effect = true;
                    self.effect_remaining = ROM_EFFECT_LENGTHS[usize::from(id)];
                    if self.effect_remaining == 0 {
                        self.effect_remaining = u32::MAX;
                    }
                    self.music.mute(ROM_EFFECT_MASKS[usize::from(id)]);
                }
                AudioEvent::Volume(volume) => self.volume = volume,
                _ => {}
            }
        }
        // Keep at most two VBlank-sized chunks queued (about 33 ms).
        // SAFETY: the device remains open until this owner is dropped.
        while unsafe { SDL_GetQueuedAudioSize(self.device) } < 5880 {
            let mut samples = [0i16; 1470];
            if self.music_id != 0 {
                self.music.samples(&mut samples)?;
            }
            if self.effect {
                let mut effect = [0i16; 1470];
                self.effects.samples(&mut effect)?;
                for (out, fx) in samples.iter_mut().zip(effect) {
                    *out = out.saturating_add(fx);
                }
                if self.effect_remaining != u32::MAX {
                    self.effect_remaining =
                        self.effect_remaining.saturating_sub(effect.len() as u32);
                }
                if self.effect_remaining == 0 {
                    self.effect = false;
                    self.music.mute(0);
                }
            }
            if self.volume != 0x77 {
                // The APU scales each side's mix by (volume + 1) / 8.
                let left = i32::from((self.volume >> 4) & 7) + 1;
                let right = i32::from(self.volume & 7) + 1;
                for pair in samples.as_chunks_mut::<2>().0 {
                    pair[0] = (i32::from(pair[0]) * left / 8) as i16;
                    pair[1] = (i32::from(pair[1]) * right / 8) as i16;
                }
            }
            // SAFETY: SDL copies the entire live sample array before returning.
            if unsafe { SDL_QueueAudio(self.device, samples.as_ptr().cast(), 2940) } != 0 {
                return Err(error());
            }
        }
        Ok(())
    }
}
impl Drop for NativeAudio {
    fn drop(&mut self) {
        // SAFETY: both calls use the device owned by this object, before SDL quits.
        unsafe {
            SDL_ClearQueuedAudio(self.device);
            SDL_CloseAudioDevice(self.device);
        }
    }
}
