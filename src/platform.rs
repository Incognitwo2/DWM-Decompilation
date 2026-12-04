//! Small Linux SDL2/FreeType boundary. All native handles are owned here.
//! Public drawing/event APIs expose no pointers; game logic is entirely safe Rust.
use crate::input::{DOWN, InputSource, LEFT, RIGHT, UP};
use std::{
    collections::{HashMap, VecDeque},
    ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_ulong, c_void},
    marker::PhantomData,
    process::Command,
    ptr::{self, NonNull},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

const LOGICAL_WIDTH: c_int = 160;
const LOGICAL_HEIGHT: c_int = 144;
const SDL_WINDOW_FULLSCREEN: u32 = 0x0001;
const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = SDL_WINDOW_FULLSCREEN | 0x1000;
const SDL_RENDERER_SOFTWARE: u32 = 0x0001;
const SDL_RENDERER_ACCELERATED: u32 = 0x0002;
const SDL_RENDERER_PRESENTVSYNC: u32 = 0x0004;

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
struct RendererInfo {
    name: *const c_char,
    flags: u32,
    num_texture_formats: u32,
    texture_formats: [u32; 16],
    max_texture_width: c_int,
    max_texture_height: c_int,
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
    fn SDL_GetRendererInfo(renderer: *mut c_void, info: *mut RendererInfo) -> c_int;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_GetRendererOutputSize(renderer: *mut c_void, w: *mut c_int, h: *mut c_int) -> c_int;
    fn SDL_RenderSetLogicalSize(renderer: *mut c_void, w: c_int, h: c_int) -> c_int;
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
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
fn glyph_pixel(row: &[u8], column: usize, pixel_mode: u8) -> bool {
    match pixel_mode {
        // FT_PIXEL_MODE_MONO stores the leftmost pixel in the high bit.
        1 => row
            .get(column / 8)
            .is_some_and(|byte| byte & (0x80 >> (column % 8)) != 0),
        // FT_PIXEL_MODE_GRAY uses a byte per pixel.
        2 => row.get(column).is_some_and(|&coverage| coverage > 48),
        _ => false,
    }
}
struct NativeFont {
    library: *mut c_void,
    face: *mut FtFacePrefix,
}
impl NativeFont {
    fn open_face(&mut self, path: &CStr, index: c_long) -> bool {
        let mut face = ptr::null_mut();
        // SAFETY: the library is alive and path is a valid C string for this call.
        if unsafe { FT_New_Face(self.library, path.as_ptr(), index, &mut face) } != 0 {
            return false;
        }
        self.face = face;
        true
    }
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
fn system_monospace_face() -> Option<(CString, c_long)> {
    let output = Command::new("fc-match")
        .args(["--format=%{file}\\n%{index}", "monospace"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    // Split from the end so a newline in a Linux font path remains part of it.
    let mut fields = output.stdout.rsplitn(2, |&byte| byte == b'\n');
    let index = std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
    let file = fields.next().filter(|file| !file.is_empty())?;
    if index < 0 {
        return None;
    }
    Some((CString::new(file).ok()?, index))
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
        c"/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
        c"/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        c"/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        c"/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
    ] {
        if native.open_face(path, 0) {
            break;
        }
    }
    if native.face.is_null()
        && let Some((path, index)) = system_monospace_face()
    {
        native.open_face(&path, index);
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
            if matches!(bitmap.pixel_mode, 1 | 2) && !bitmap.buffer.is_null() {
                for row in 0..bitmap.rows {
                    // FreeType's signed pitch reaches the next row in either orientation.
                    let start = bitmap.buffer.offset(row as isize * bitmap.pitch as isize);
                    let scanline =
                        std::slice::from_raw_parts(start, bitmap.pitch.unsigned_abs() as usize);
                    for col in 0..bitmap.width {
                        if glyph_pixel(scanline, col as usize, bitmap.pixel_mode) {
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
    ControllerKey {
        source: InputSource,
        key: i32,
        pressed: bool,
    },
    ControllerRemoved(i32),
    ControllerRemapped(i32),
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
        11 => UP,
        12 => DOWN,
        13 => LEFT,
        14 => RIGHT,
        _ => return None,
    })
}
/// The left stick as a D-pad. `held` is the axis' current direction (-1, 0
/// or 1). Half travel presses a direction, and a quarter travel releases it.
fn stick_direction(held: i8, value: i16) -> i8 {
    let value = i32::from(value);
    if value >= 16_384 {
        1
    } else if value <= -16_384 {
        -1
    } else if value.abs() < 8_192 {
        0
    } else {
        held
    }
}
pub const F11: i32 = 1_073_741_892;
struct Controller {
    handle: NonNull<c_void>,
    stick: [i8; 2],
}
pub struct Platform {
    window: NonNull<c_void>,
    renderer: NonNull<c_void>,
    renderer_vsync: bool,
    glyphs: Vec<Glyph>,
    /// Open controllers by joystick instance ID.
    controllers: HashMap<i32, Controller>,
    pending: VecDeque<Event>,
    session: Rc<Session>,
}
fn error() -> String {
    // SAFETY: SDL_GetError returns a static, null-terminated string.
    unsafe {
        CStr::from_ptr(SDL_GetError())
            .to_string_lossy()
            .into_owned()
    }
}

fn update_integer_scale(renderer: NonNull<c_void>) {
    let (mut width, mut height) = (0, 0);
    // SAFETY: the renderer is live and both output dimensions are writable.
    unsafe {
        if SDL_GetRendererOutputSize(renderer.as_ptr(), &mut width, &mut height) == 0 {
            let whole_pixels = width >= LOGICAL_WIDTH && height >= LOGICAL_HEIGHT;
            SDL_RenderSetIntegerScale(renderer.as_ptr(), c_int::from(whole_pixels));
        }
    }
}

impl Platform {
    pub fn new() -> Result<Self, String> {
        let session = Rc::new(Session::acquire()?);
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
                LOGICAL_WIDTH * 4,
                LOGICAL_HEIGHT * 4,
                0x20 | 0x2000,
            )) else {
                let e = error();
                return Err(e);
            };
            let mut renderer = SDL_CreateRenderer(
                window.as_ptr(),
                -1,
                SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC,
            );
            if renderer.is_null() {
                renderer = SDL_CreateRenderer(window.as_ptr(), -1, SDL_RENDERER_SOFTWARE);
            }
            let Some(renderer) = NonNull::new(renderer) else {
                let e = error();
                SDL_DestroyWindow(window.as_ptr());
                return Err(e);
            };
            // SDL can accept the renderer request while dropping vsync.
            let mut info = std::mem::MaybeUninit::<RendererInfo>::uninit();
            let renderer_vsync = SDL_GetRendererInfo(renderer.as_ptr(), info.as_mut_ptr()) == 0
                && (*info.as_ptr()).flags & SDL_RENDERER_PRESENTVSYNC != 0;
            if SDL_RenderSetLogicalSize(renderer.as_ptr(), LOGICAL_WIDTH, LOGICAL_HEIGHT) != 0 {
                let e = error();
                SDL_DestroyRenderer(renderer.as_ptr());
                SDL_DestroyWindow(window.as_ptr());
                return Err(e);
            }
            update_integer_scale(renderer);
            Ok(Self {
                window,
                renderer,
                renderer_vsync,
                glyphs,
                controllers: HashMap::new(),
                pending: VecDeque::new(),
                session,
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
                // Size and display changes can change the drawable pixel count.
                0x200 if matches!(event.window.event, 6 | 18) => {
                    update_integer_scale(self.renderer);
                    Event::Other
                }
                // SDL_WINDOWEVENT_FOCUS_LOST: clear held input when tabbing away.
                0x200 if event.window.event == 13 => {
                    for controller in self.controllers.values_mut() {
                        controller.stick = [0; 2];
                    }
                    Event::FocusLost
                }
                0x200 if event.window.event == 14 => Event::Quit,
                0x650 => {
                    self.queue_stick_events(event.caxis);
                    self.pending.pop_front().unwrap_or(Event::Other)
                }
                0x651 | 0x652 if self.controllers.contains_key(&event.cbutton.which) => {
                    match controller_button_key(event.cbutton.button) {
                        Some(key) => Event::ControllerKey {
                            source: InputSource::ControllerButton(event.cbutton.which),
                            key,
                            pressed: event.kind == 0x651,
                        },
                        None => Event::Other,
                    }
                }
                // SDL reports controllers already plugged in at start-up as
                // added too.
                0x653 => {
                    self.open_controller(event.cdevice.which);
                    Event::Other
                }
                0x654 => {
                    let id = event.cdevice.which;
                    self.close_controller(id);
                    Event::ControllerRemoved(id)
                }
                0x655 => {
                    let id = event.cdevice.which;
                    if let Some(controller) = self.controllers.get_mut(&id) {
                        controller.stick = [0; 2];
                        Event::ControllerRemapped(id)
                    } else {
                        Event::Other
                    }
                }
                _ => Event::Other,
            })
        }
    }
    fn queue_stick_events(&mut self, event: ControllerAxisEvent) {
        let Some(controller) = self.controllers.get_mut(&event.which) else {
            return;
        };
        let keys = match event.axis {
            0 => [LEFT, RIGHT],
            1 => [UP, DOWN],
            _ => return,
        };
        let held = &mut controller.stick[usize::from(event.axis)];
        let next = stick_direction(*held, event.value);
        if next != *held {
            for (direction, pressed) in [(*held, false), (next, true)] {
                if direction != 0 {
                    self.pending.push_back(Event::ControllerKey {
                        source: InputSource::ControllerStick(event.which),
                        key: keys[usize::from(direction > 0)],
                        pressed,
                    });
                }
            }
            *held = next;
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
            if id < 0 {
                SDL_GameControllerClose(controller.as_ptr());
                return;
            }
            match self.controllers.entry(id) {
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(Controller {
                        handle: controller,
                        stick: [0; 2],
                    });
                }
                // Opening twice adds a reference; drop the extra one.
                std::collections::hash_map::Entry::Occupied(_) => {
                    SDL_GameControllerClose(controller.as_ptr())
                }
            }
        }
    }
    fn close_controller(&mut self, id: i32) {
        if let Some(controller) = self.controllers.remove(&id) {
            // SAFETY: the handle was opened by `open_controller` and is
            // closed exactly once, here or in Drop.
            unsafe { SDL_GameControllerClose(controller.handle.as_ptr()) };
        }
    }
    /// Switches between the window and desktop-sized fullscreen.
    pub fn toggle_fullscreen(&mut self) -> Result<(), String> {
        // SAFETY: the window is owned and alive on this thread.
        unsafe {
            let flags = SDL_GetWindowFlags(self.window.as_ptr());
            let mode = if flags & SDL_WINDOW_FULLSCREEN != 0 {
                0
            } else {
                SDL_WINDOW_FULLSCREEN_DESKTOP
            };
            if SDL_SetWindowFullscreen(self.window.as_ptr(), mode) != 0 {
                return Err(error());
            }
        }
        update_integer_scale(self.renderer);
        Ok(())
    }
    pub(crate) fn clear(&mut self) {
        // SAFETY: this platform owns a live renderer on the current thread.
        unsafe {
            SDL_SetRenderDrawColor(self.renderer.as_ptr(), 0, 0, 0, 255);
            SDL_RenderClear(self.renderer.as_ptr());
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
    fn glyph(&self, ch: char) -> &Glyph {
        self.glyphs
            .get(ch.to_ascii_uppercase() as usize)
            .unwrap_or(&self.glyphs[usize::from(b'?')])
    }
    pub fn text_width(&self, text: &str) -> i32 {
        text.chars().map(|ch| self.glyph(ch).advance).sum()
    }
    pub fn text(&mut self, mut x: i32, baseline: i32, text: &str, c: Color) {
        // SAFETY: renderer is alive; glyph points are owned Rust values and SDL
        // clips coordinates to the logical render target.
        unsafe {
            SDL_SetRenderDrawColor(self.renderer.as_ptr(), c.0, c.1, c.2, 255);
            for ch in text.chars() {
                let glyph = self.glyph(ch);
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
    pub fn uses_vsync(&self) -> bool {
        self.renderer_vsync
    }
    /// Read the physical framebuffer for headless rendering regression checks.
    pub fn pixels(&mut self) -> Result<Vec<u8>, String> {
        let (mut width, mut height) = (0, 0);
        // SAFETY: the renderer is live and both output pointers are writable.
        if unsafe { SDL_GetRendererOutputSize(self.renderer.as_ptr(), &mut width, &mut height) }
            != 0
        {
            return Err(error());
        }
        if width <= 0 || height <= 0 {
            return Err("The SDL renderer has no framebuffer".into());
        }
        let pitch = width.checked_mul(4).ok_or("Framebuffer is too wide")?;
        let len = (pitch as usize)
            .checked_mul(height as usize)
            .ok_or("Framebuffer is too large")?;
        let mut data = vec![0; len];
        let rect = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        let renderer = self.renderer.as_ptr();
        // SAFETY: the explicit rectangle limits writes to the allocated buffer.
        unsafe {
            // SDL clips readback to the viewport. Read the full physical output
            // with logical sizing disabled, then restore it for the next draw.
            if SDL_RenderSetLogicalSize(renderer, 0, 0) != 0 {
                return Err(error());
            }
            let status = SDL_RenderReadPixels(
                renderer,
                &rect,
                if cfg!(target_endian = "little") {
                    0x16762004
                } else {
                    0x16462004
                },
                data.as_mut_ptr().cast(),
                pitch,
            );
            let read_error = (status != 0).then(error);
            if SDL_RenderSetLogicalSize(renderer, LOGICAL_WIDTH, LOGICAL_HEIGHT) != 0 {
                return Err(error());
            }
            if let Some(error) = read_error {
                return Err(error);
            }
        }
        Ok(data)
    }
}
impl Drop for Platform {
    fn drop(&mut self) {
        // SAFETY: handles are private, uniquely owned, and destroyed in dependency order.
        unsafe {
            for controller in self.controllers.values() {
                SDL_GameControllerClose(controller.handle.as_ptr());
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
        fn SDL_WasInit(flags: u32) -> u32;
        fn SDL_PushEvent(event: *mut SdlEvent) -> c_int;
        fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int);
        fn SDL_GetWindowID(window: *mut c_void) -> u32;
        fn SDL_RenderGetIntegerScale(renderer: *mut c_void) -> c_int;
        fn SDL_JoystickAttachVirtual(
            kind: c_int,
            axes: c_int,
            buttons: c_int,
            hats: c_int,
        ) -> c_int;
        fn SDL_JoystickDetachVirtual(device_index: c_int) -> c_int;
        fn SDL_JoystickGetDeviceInstanceID(device_index: c_int) -> i32;
    }
    #[test]
    fn glyph_rows_handle_packed_and_grayscale_pixels() {
        let packed = [0b1000_0001];
        assert!(glyph_pixel(&packed, 0, 1));
        assert!(!glyph_pixel(&packed, 1, 1));
        assert!(glyph_pixel(&packed, 7, 1));
        assert!(!glyph_pixel(&packed, 8, 1));
        assert!(!glyph_pixel(&[48, 96], 0, 2));
        assert!(glyph_pixel(&[48, 96], 1, 2));
        assert!(!glyph_pixel(&[48, 96], 2, 2));
    }
    #[test]
    #[ignore = "Requires SDL video; make check uses the dummy driver"]
    fn native_framebuffer_readback_tracks_window_size() {
        let mut platform = Platform::new().unwrap();
        for (width, height) in [(800, 720), (80, 72), (480, 432)] {
            // SAFETY: the owned window is live and operated on this thread.
            unsafe { SDL_SetWindowSize(platform.window.as_ptr(), width, height) };
            while platform.poll_event().is_some() {}
            // SAFETY: the renderer is still owned by the live platform.
            let integer_scale = unsafe { SDL_RenderGetIntegerScale(platform.renderer.as_ptr()) };
            assert_eq!(
                integer_scale,
                c_int::from(width >= LOGICAL_WIDTH && height >= LOGICAL_HEIGHT)
            );
            platform.fill(0, 0, 160, 144, Color(27, 38, 49));
            let pixels = platform.pixels().unwrap();
            assert_eq!(pixels.len(), (width * height * 4) as usize);
            let mismatch = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .find(|(_, pixel)| pixel[..3] != [27, 38, 49]);
            assert!(
                mismatch.is_none(),
                "{width}×{height} first mismatch {mismatch:?}"
            );
            platform.fill(0, 0, 8, 8, Color(255, 0, 0));
            platform.fill(152, 136, 8, 8, Color(0, 0, 255));
            let pixels = platform.pixels().unwrap();
            assert_eq!(pixels[..3], [255, 0, 0]);
            assert_eq!(pixels[pixels.len() - 4..pixels.len() - 1], [0, 0, 255]);
        }
    }
    #[test]
    #[ignore = "Requires SDL video; make check uses the dummy driver"]
    fn native_frames_clear_the_borders_outside_the_canvas() {
        let mut platform = Platform::new().unwrap();
        // SAFETY: the owned window is live and operated on this thread.
        unsafe { SDL_SetWindowSize(platform.window.as_ptr(), 500, 450) };
        while platform.poll_event().is_some() {}
        // SAFETY: the owned renderer is live and operated on this thread.
        unsafe {
            SDL_SetRenderDrawColor(platform.renderer.as_ptr(), 255, 0, 0, 255);
            assert_eq!(SDL_RenderClear(platform.renderer.as_ptr()), 0);
        }
        assert_eq!(platform.pixels().unwrap()[..3], [255, 0, 0]);

        let mut game = crate::game::Game::default();
        game.boot_front_end();
        crate::render::draw(&mut game, &mut platform);

        let pixels = platform.pixels().unwrap();
        assert_eq!(pixels[..3], [0, 0, 0]);
        assert_eq!(pixels[pixels.len() - 4..pixels.len() - 1], [0, 0, 0]);
        let center = (225 * 500 + 250) * 4;
        assert_ne!(pixels[center..center + 3], [0, 0, 0]);
    }
    #[test]
    #[ignore = "Requires SDL video and audio; make check uses the dummy drivers"]
    fn native_audio_keeps_sdl_alive_after_the_window_closes() {
        let platform = Platform::new().unwrap();
        let mut audio = NativeAudio::new(&platform).unwrap();
        drop(platform);

        assert!(Platform::new().is_err());
        audio.pump(&mut crate::game::Game::default()).unwrap();

        drop(audio);
        assert!(Platform::new().is_ok());
    }
    #[test]
    #[ignore = "Requires SDL video and audio; make check uses the dummy drivers"]
    fn native_audio_releases_the_audio_subsystem_while_the_window_stays_open() {
        let platform = Platform::new().unwrap();
        for _ in 0..2 {
            let audio = NativeAudio::new(&platform).unwrap();
            // SAFETY: SDL reports the flags for the live process-wide session.
            assert_ne!(unsafe { SDL_WasInit(SDL_INIT_AUDIO) }, 0);
            drop(audio);
            assert_eq!(unsafe { SDL_WasInit(SDL_INIT_AUDIO) }, 0);
        }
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

        event.window = WindowEvent {
            kind: 0x200,
            timestamp: 0,
            // SAFETY: SDL issued this window handle and the platform still owns it.
            window_id: unsafe { SDL_GetWindowID(platform.window.as_ptr()) },
            event: 14,
            padding: [0; 3],
            data1: 0,
            data2: 0,
        };
        // SAFETY: the complete window event is initialized in the union storage.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::Quit));

        event.kind = 0x100;
        // SAFETY: type selects SDL's quit variant, whose remaining fields are initialized.
        assert_eq!(unsafe { SDL_PushEvent(&mut event) }, 1);
        assert_eq!(next_event(&mut platform), Some(Event::Quit));
    }
    #[test]
    #[ignore = "Requires SDL video; make check uses the dummy driver"]
    fn native_controller_events() {
        fn next_event(platform: &mut Platform) -> Option<Event> {
            (0..20).find_map(|_| platform.poll_event().filter(|event| *event != Event::Other))
        }
        fn attach_controller() -> (c_int, i32) {
            // SAFETY: SDL is initialized on this thread. Type 1 is a game controller.
            let index = unsafe { SDL_JoystickAttachVirtual(1, 6, 15, 0) };
            assert!(index >= 0, "{}", error());
            // SAFETY: the device index came from the successful attach call.
            let id = unsafe { SDL_JoystickGetDeviceInstanceID(index) };
            assert!(id >= 0, "{}", error());
            (index, id)
        }
        fn push(event: &mut SdlEvent) {
            // SAFETY: SDL copies the initialized event from writable union storage.
            assert_eq!(unsafe { SDL_PushEvent(event) }, 1);
        }
        let controller_key = |source, key, pressed| {
            Some(Event::ControllerKey {
                source,
                key,
                pressed,
            })
        };
        let mut platform = Platform::new().unwrap();
        let (_, first) = attach_controller();
        let (second_index, second) = attach_controller();
        while next_event(&mut platform).is_some() {}
        let mut event = SdlEvent { padding: [0; 7] };
        event.cbutton = ControllerButtonEvent {
            kind: 0x651,
            timestamp: 0,
            which: first,
            button: 0,
            state: 1,
            padding: [0; 2],
        };
        push(&mut event);
        let button = InputSource::ControllerButton(first);
        assert_eq!(
            next_event(&mut platform),
            controller_key(button, b'z' as i32, true)
        );
        event.kind = 0x652;
        push(&mut event);
        assert_eq!(
            next_event(&mut platform),
            controller_key(button, b'z' as i32, false)
        );
        // A stick swung from right to left releases one key and presses the
        // other, queued over two polls.
        let mut push_axis = |which, value| {
            event.caxis = ControllerAxisEvent {
                kind: 0x650,
                timestamp: 0,
                which,
                axis: 0,
                padding: [0; 3],
                value,
                padding4: 0,
            };
            push(&mut event);
        };
        push_axis(first, i16::MAX);
        push_axis(first, i16::MIN);
        let stick = InputSource::ControllerStick(first);
        assert_eq!(
            next_event(&mut platform),
            controller_key(stick, RIGHT, true)
        );
        assert_eq!(
            next_event(&mut platform),
            controller_key(stick, RIGHT, false)
        );
        assert_eq!(next_event(&mut platform), controller_key(stick, LEFT, true));

        // A second controller can move the same axis independently.
        push_axis(second, i16::MIN);
        assert_eq!(
            next_event(&mut platform),
            controller_key(InputSource::ControllerStick(second), LEFT, true)
        );
        // SAFETY: the second virtual device is still attached at this index.
        assert_eq!(unsafe { SDL_JoystickDetachVirtual(second_index) }, 0);
        assert_eq!(
            next_event(&mut platform),
            Some(Event::ControllerRemoved(second))
        );
        push_axis(second, i16::MAX);
        push_axis(first, 0);
        assert_eq!(
            next_event(&mut platform),
            controller_key(stick, LEFT, false)
        );

        push_axis(first, i16::MAX);
        assert_eq!(
            next_event(&mut platform),
            controller_key(stick, RIGHT, true)
        );
        let mut remap = SdlEvent { padding: [0; 7] };
        remap.cdevice = ControllerDeviceEvent {
            kind: 0x655,
            timestamp: 0,
            which: first,
        };
        push(&mut remap);
        assert_eq!(
            next_event(&mut platform),
            Some(Event::ControllerRemapped(first))
        );
        push_axis(first, i16::MAX);
        assert_eq!(
            next_event(&mut platform),
            controller_key(stick, RIGHT, true)
        );
        platform.toggle_fullscreen().unwrap();
        // SAFETY: the window remains owned by this platform.
        let flags = unsafe { SDL_GetWindowFlags(platform.window.as_ptr()) };
        assert_eq!(
            flags & SDL_WINDOW_FULLSCREEN_DESKTOP,
            SDL_WINDOW_FULLSCREEN_DESKTOP
        );
        platform.toggle_fullscreen().unwrap();
        // SAFETY: the window remains owned by this platform.
        let flags = unsafe { SDL_GetWindowFlags(platform.window.as_ptr()) };
        assert_eq!(flags & SDL_WINDOW_FULLSCREEN, 0);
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
        assert_eq!(stick_direction(0, 12_000), 0);
        assert_eq!(stick_direction(0, 20_000), 1);
        // Between a quarter and half travel the direction holds.
        assert_eq!(stick_direction(1, 12_000), 1);
        assert_eq!(stick_direction(1, 4_000), 0);
        assert_eq!(stick_direction(1, i16::MIN), -1);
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
const SDL_INIT_AUDIO: u32 = 0x10;

#[link(name = "SDL2")]
unsafe extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_QuitSubSystem(flags: u32);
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
    _session: Rc<Session>,
}
impl NativeAudio {
    pub fn new(platform: &Platform) -> Result<Self, String> {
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
            if SDL_InitSubSystem(SDL_INIT_AUDIO) != 0 {
                return Err(error());
            }
            let device = SDL_OpenAudioDevice(ptr::null(), 0, &wanted, ptr::null_mut(), 0);
            if device == 0 {
                let error = error();
                SDL_QuitSubSystem(SDL_INIT_AUDIO);
                return Err(error);
            }
            SDL_PauseAudioDevice(device, 0);
            device
        };
        Ok(Self {
            device,
            music,
            effects,
            music_id: 0,
            effect: false,
            effect_remaining: 0,
            volume: 0x77,
            _session: Rc::clone(&platform.session),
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
        const CHUNK_SAMPLES: usize = 1470;
        const CHUNK_BYTES: u32 = (CHUNK_SAMPLES * std::mem::size_of::<i16>()) as u32;
        // Fill about 33 ms of audio from one queue reading so a fast-draining
        // device always yields back to the event loop.
        // SAFETY: the device remains open until this owner is dropped.
        let queued = unsafe { SDL_GetQueuedAudioSize(self.device) };
        let chunks = (2 * CHUNK_BYTES)
            .saturating_sub(queued)
            .div_ceil(CHUNK_BYTES);
        for _ in 0..chunks {
            let mut samples = [0i16; CHUNK_SAMPLES];
            if self.music_id != 0 {
                self.music.samples(&mut samples)?;
            }
            if self.effect {
                let mut effect = [0i16; CHUNK_SAMPLES];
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
            if unsafe { SDL_QueueAudio(self.device, samples.as_ptr().cast(), CHUNK_BYTES) } != 0 {
                return Err(error());
            }
        }
        Ok(())
    }
}
impl Drop for NativeAudio {
    fn drop(&mut self) {
        // SAFETY: this object owns the device and one audio subsystem reference.
        unsafe {
            SDL_ClearQueuedAudio(self.device);
            SDL_CloseAudioDevice(self.device);
            SDL_QuitSubSystem(SDL_INIT_AUDIO);
        }
    }
}
