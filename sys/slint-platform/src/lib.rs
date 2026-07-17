use core::cell::{Cell, RefCell};
use core::sync::atomic::{compiler_fence, Ordering};
use std::rc::Rc;
use vespera_sys::{crepusculum, vbus, sysstd, fflags, mman, stdio, shm};

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PlatformError, Rgb8Pixel};
use vespera_sys::realm::RealmID;
use vespera_sys::shm::HANDLE;

unsafe fn _c_str_to_slice(c_str: &[i8; 64]) -> &str {
    let len = c_str.iter().position(|&c| c == 0).unwrap_or(64);
    let bytes = core::slice::from_raw_parts(c_str.as_ptr() as *const u8, len);
    core::str::from_utf8_unchecked(bytes)
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct VesperaPixel(pub u32);

impl slint::platform::software_renderer::TargetPixel for VesperaPixel {
    fn blend(&mut self, color: PremultipliedRgbaColor) {
        let inv_alpha = 255u32 - color.alpha as u32;

        let dst_b = self.0 & 0xFF;
        let dst_g = (self.0 >> 8) & 0xFF;
        let dst_r = (self.0 >> 16) & 0xFF;

        // premultiplied-over: out = src + dst * (1 - src.alpha)
        let out_r = color.red as u32 + (dst_r * inv_alpha) / 255;
        let out_g = color.green as u32 + (dst_g * inv_alpha) / 255;
        let out_b = color.blue as u32 + (dst_b * inv_alpha) / 255;

        self.0 = (255u32 << 24) | (out_r << 16) | (out_g << 8) | out_b;
    }

    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self((255u32 << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    }
}

pub struct VesperaWindow {
    pub window_id: u32,

    pub width: Cell<u32>,
    pub height: Cell<u32>,

    pub sync: *mut crepusculum::crep_sync_t,

    fb: Cell<*mut VesperaPixel>,
    fb_size: Cell<usize>,

    fb_shm_fd: HANDLE,
}

impl VesperaWindow {
    pub unsafe fn new(info: &crepusculum::vbus_display_window_info_t) -> Self {
        let sync_size = core::mem::size_of::<crepusculum::crep_sync_t>();
        let fb_size = (info.width as usize)
            * (info.height as usize)
            * core::mem::size_of::<VesperaPixel>();

        let sync_shm_fd = shm::shm_open(
            info.sync_shm.as_ptr() as *const i8,
            fflags::O_RDWR as i32,
            0,
        );
        if (sync_shm_fd) < 0 {
            panic!("Slint: shm_open for sync failed");
        }

        let sync_ptr = mman::mmap(
            core::ptr::null_mut(),
            sync_size,
            (mman::PROT_READ | mman::PROT_WRITE) as u64,
            mman::MAP_SHARED as i32 as u64,
            sync_shm_fd,
            0,
        ) as *mut crepusculum::crep_sync_t;

        stdio::close(sync_shm_fd);

        if sync_ptr.is_null() {
            panic!("Slint: mmap for sync failed");
        }

        while (*sync_ptr).ready == 0 {
            core::hint::spin_loop();
        }

        let fb_shm_fd = shm::shm_open(
            info.fb_shm.as_ptr() as *const i8,
            fflags::O_RDWR as i32,
            0,
        );
        if fb_shm_fd < 0 {
            panic!("Slint: shm_open for framebuffer failed");
        }

        let fb_ptr = mman::mmap(
            core::ptr::null_mut(),
            fb_size,
            (mman::PROT_READ | mman::PROT_WRITE) as u64,
            mman::MAP_SHARED as u64,
            fb_shm_fd,
            0,
        ) as *mut VesperaPixel;

        // NOTE: fb_shm_fd is intentionally NOT closed here anymore.
        // We keep it around so resize() can re-mmap the (presumably
        // ftruncate'd) shm segment at its new size.

        if fb_ptr.is_null() {
            panic!("Slint: mmap for framebuffer failed");
        }

        Self {
            window_id: info.window_id,
            width: Cell::new(info.width),
            height: Cell::new(info.height),
            sync: sync_ptr,
            fb: Cell::new(fb_ptr),
            fb_size: Cell::new(fb_size),
            fb_shm_fd,
        }
    }

    /// Rust equivalent of stella_window_resize: unmap the old
    /// framebuffer, re-mmap the shm segment at the new size, and
    /// update width/height/fb/fb_size in place.
    pub unsafe fn resize(&self, new_w: u32, new_h: u32) {
        if self.width.get() == new_w && self.height.get() == new_h {
            return;
        }

        let old_fb = self.fb.get();
        if !old_fb.is_null() {
            mman::munmap(old_fb as *mut _, self.fb_size.get());
            self.fb.set(core::ptr::null_mut());
        }

        let new_fb_size = (new_w as usize)
            * (new_h as usize)
            * core::mem::size_of::<VesperaPixel>();

        // Assumes the compositor side has already grown (ftruncate'd)
        // the fb shm segment to new_fb_size before sending
        // WindowConfigure, just like the old C code assumed.
        let new_fb = mman::mmap(
            core::ptr::null_mut(),
            new_fb_size,
            (mman::PROT_READ | mman::PROT_WRITE) as u64,
            mman::MAP_SHARED as u64,
            self.fb_shm_fd,
            0,
        ) as *mut VesperaPixel;

        if new_fb.is_null() {
            eprintln!(
                "Vespera: window_resize mmap failed ({}x{})",
                new_w, new_h
            );
            return;
        }

        self.fb.set(new_fb);
        self.fb_size.set(new_fb_size);
        self.width.set(new_w);
        self.height.set(new_h);
    }
}

impl Drop for VesperaWindow {
    fn drop(&mut self) {
        unsafe {
            let sync_size = core::mem::size_of::<crepusculum::crep_sync_t>();
            mman::munmap(self.sync as *mut _, sync_size);

            let fb = self.fb.get();
            if !fb.is_null() {
                mman::munmap(fb as *mut _, self.fb_size.get());
            }
            stdio::close(self.fb_shm_fd);

            let mut payload: crepusculum::vbus_payload_t = core::mem::zeroed();
            payload.destroy_window.window_id = self.window_id;

            vbus::vbus_signal(
                crepusculum::VBUS_IFACE_DISPLAY.as_ptr() as *const i8,
                crepusculum::VBUS_DISP_DESTROY_WINDOW.as_ptr() as *const i8,
                std::process::id() as RealmID,
                &payload as *const _ as *const _,
                core::mem::size_of::<crepusculum::vbus_display_window_id_t>() as u64,
            );
        }
    }
}

pub struct VesperaWindowAdapter {
    pub slint_adapter: Rc<MinimalSoftwareWindow>,
    pub window: VesperaWindow,
}

impl VesperaWindowAdapter {
    pub fn render_and_commit(&self) {
        let width = self.window.width.get() as usize;
        let height = self.window.height.get() as usize;

        let fb = self.window.fb.get();
        if fb.is_null() {
            // Framebuffer not (yet) mapped, e.g. right after a failed resize.
            return;
        }

        let pixel_slice = unsafe {
            core::slice::from_raw_parts_mut(fb, width * height)
        };

        let did_render = self.slint_adapter.draw_if_needed(|renderer| {
            renderer.render(pixel_slice, width);
        });

        if !did_render {
            return;
        }

        unsafe {
            compiler_fence(Ordering::SeqCst);
            core::ptr::write_volatile(&mut (*self.window.sync).dirty, 1);

            let seq = core::ptr::read_volatile(&(*self.window.sync).seq);

            let mut payload: crepusculum::vbus_payload_t = core::mem::zeroed();
            payload.commit.window_id = self.window.window_id;
            payload.commit.seq = seq;

            vbus::vbus_signal(
                crepusculum::VBUS_IFACE_DISPLAY.as_ptr() as *const i8,
                crepusculum::VBUS_DISP_WINDOW_COMMIT.as_ptr() as *const i8,
                0, // RealmID
                &payload as *const _ as *const _,
                core::mem::size_of::<crepusculum::vbus_display_commit_t>() as u64,
            );
        }
    }

    pub fn resize(&self, new_w: u32, new_h: u32) {
        unsafe {
            self.window.resize(new_w, new_h);
        }

        self.slint_adapter
            .set_size(slint::PhysicalSize::new(new_w, new_h));

        self.slint_adapter.window().request_redraw();
    }
}

pub struct VesperaPlatform {
    active_adapter: RefCell<Option<Rc<VesperaWindowAdapter>>>,
    last_buttons: RefCell<u32>,
    requested_size: RefCell<(u32, u32)>,
}

impl VesperaPlatform {
    pub fn new() -> Self {
        Self {
            active_adapter: RefCell::new(None),
            last_buttons: RefCell::new(0),
            requested_size: RefCell::new((640, 480)),
        }
    }

    pub fn init() {
        let res = unsafe {
            vbus::vbus_subscribe(
                crepusculum::VBUS_IFACE_DISPLAY.as_ptr() as *const i8,
                b"\0".as_ptr() as *const i8,
            )
        };
        if res < 0 {
            panic!("VesperaOS: vbus_subscribe failed: {}", res);
        }

    }

    pub fn set_next_window_size(&self, width: u32, height: u32) {
        *self.requested_size.borrow_mut() = (width, height);
        println!("changed window size to {}x{}", width, height);
    }
}

impl Platform for VesperaPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let (width, height) = *self.requested_size.borrow();

        unsafe {
            let mut create_payload: crepusculum::vbus_payload_t = core::mem::zeroed();
            println!("CREATING WINDOW VIA VBUS with width {} and height {}", width, height);
            create_payload.create_window.width = width;
            create_payload.create_window.height = height;
            create_payload.create_window.flags = 0;

            let title = b"Vespera App\0";
            core::ptr::copy_nonoverlapping(
                title.as_ptr() as *const i8,
                create_payload.create_window.title.as_mut_ptr(),
                title.len(),
            );

            let mut sent_serial: u64 = 0;

            let res = vbus::vbus_call(
                crepusculum::VBUS_IFACE_DISPLAY.as_ptr() as *const i8,
                crepusculum::VBUS_DISP_CREATE_WINDOW.as_ptr() as *const i8,
                std::process::id() as RealmID,
                &create_payload as *const _ as *const _,
                core::mem::size_of::<crepusculum::vbus_display_create_window_t>() as u32,
                &mut sent_serial as *mut u64,
            );

            if res < 0 {
                return Err(PlatformError::Other("VesperaOS: vbus_call failed to emit".into()));
            }

            let mut info_payload: crepusculum::vbus_display_window_info_t = core::mem::zeroed();
            let mut success = false;

            loop {
                let mut header: vbus::vbus_header_t = core::mem::zeroed();
                let mut reply_payload: crepusculum::vbus_payload_t = core::mem::zeroed();

                let r = vbus::vbus_recv(
                    &mut header,
                    &mut reply_payload as *mut _ as *mut _,
                    core::mem::size_of::<crepusculum::vbus_payload_t>() as usize,
                );

                if r < 0 {
                    continue;
                }

                if header.type_ == vbus::VBUS_MSG_RETURN && header.reply_serial == sent_serial {
                    info_payload = reply_payload.window_info;
                    success = true;
                    break;
                }
            }

            if !success || info_payload.window_id == 0 {
                return Err(PlatformError::Other("VesperaOS: Failed to receive window info via vbus return".into()));
            }

            let slint_adapter = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);

            slint_adapter.set_size(slint::PhysicalSize::new(width, height));

            let vespera_window = VesperaWindow::new(&info_payload);
            let adapter = Rc::new(VesperaWindowAdapter {
                slint_adapter: slint_adapter.clone(),
                window: vespera_window,
            });

            *self.active_adapter.borrow_mut() = Some(adapter.clone());

            Ok(slint_adapter as Rc<dyn WindowAdapter>)
        }
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        let adapter = self.active_adapter.borrow().clone().ok_or_else(|| {
            PlatformError::Other("No active window adapter initialized".into())
        })?;

        loop {
            unsafe {
                let mut header: vbus::vbus_header_t = core::mem::zeroed();
                let mut payload: crepusculum::vbus_payload_t = core::mem::zeroed();

                loop {
                    let r = vbus::vbus_recv(
                        &mut header,
                        &mut payload as *mut _ as *mut _,
                        core::mem::size_of::<crepusculum::vbus_payload_t>() as usize,
                    );

                    if r != 1 {
                        break;
                    }

                    let interface_slice = core::slice::from_raw_parts(header.interface.as_ptr() as *const u8, header.interface.len());
                    let member_slice = core::slice::from_raw_parts(header.member.as_ptr() as *const u8, header.member.len());

                    if header.type_ == vbus::VBUS_MSG_SIGNAL {
                        if member_slice.starts_with(b"InputEvent") {
                            let input = &payload.input;
                            if input.window_id == adapter.window.window_id {

                                let position = LogicalPosition::new(input.local_x as f32, input.local_y as f32);

                                if input.type_ == vespera_sys::mice::mice_event_type_MICE_EVENT_MOVE {
                                    adapter.slint_adapter.window().dispatch_event(WindowEvent::PointerMoved { position });
                                } else if input.type_ == vespera_sys::mice::mice_event_type_MICE_EVENT_BUTTON {
                                    let last_btns = *self.last_buttons.borrow();
                                    let current_btns = input.buttons;

                                    let pressed = current_btns & !last_btns;
                                    let released = !current_btns & last_btns;

                                    *self.last_buttons.borrow_mut() = current_btns;

                                    let button = match input.button_id {
                                        vespera_sys::mice::mice_button_MICE_BUTTON_LEFT => PointerEventButton::Left,
                                        vespera_sys::mice::mice_button_MICE_BUTTON_RIGHT => PointerEventButton::Right,
                                        vespera_sys::mice::mice_button_MICE_BUTTON_MIDDLE => PointerEventButton::Middle,
                                        _ => PointerEventButton::Other,
                                    };

                                    if pressed != 0 {
                                        adapter.slint_adapter.window().dispatch_event(
                                            WindowEvent::PointerPressed { position, button }
                                        );
                                    } else if released != 0 {
                                        adapter.slint_adapter.window().dispatch_event(
                                            WindowEvent::PointerReleased { position, button }
                                        );
                                    }
                                } else if input.type_ == vespera_sys::mice::mice_event_type_MICE_EVENT_SCROLL {
                                    adapter.slint_adapter.window().dispatch_event(WindowEvent::PointerScrolled {
                                        position,
                                        delta_x: 0.0,
                                        delta_y: input.scroll as f32 * -120.0,
                                    });
                                }
                            }
                        } else if member_slice.starts_with(b"WindowConfigure") {
                            let conf = &payload.configure;
                            if conf.window_id == adapter.window.window_id {
                                adapter.resize(conf.width, conf.height);
                            }
                        } else if member_slice.starts_with(b"WindowClosed") {
                            let closed = &payload.closed;
                            if closed.window_id == adapter.window.window_id {
                                break;
                            }
                        }
                    }
                }
            }

            slint::platform::update_timers_and_animations();
            adapter.render_and_commit();
        }

        Ok(())
    }
}