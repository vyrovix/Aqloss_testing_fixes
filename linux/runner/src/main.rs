use anyhow::{bail, Context, Result};
use gio::prelude::*;
use glib::translate::from_glib_full;
use gtk::gdk;
use gtk::prelude::*;
use libloading::Library;
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::{c_char, c_void};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

const APP_ID: &str = "xyz.nokarin.aqloss";
const WINDOW_CHANNEL: &str = "aqloss/window";
const CHROME_CHANNEL: &str = "xyz.nokarin.aqloss/window_chrome";
const FILE_OPEN_CHANNEL: &str = "xyz.nokarin.aqloss/file_open";
const FILE_PICKER_CHANNEL: &str = "aqloss/file_picker";

#[repr(C)]
struct FlDartProject(c_void);
#[repr(C)]
struct FlView(c_void);
#[repr(C)]
struct FlPluginRegistrar(c_void);
#[repr(C)]
struct FlBinaryMessenger(c_void);
#[repr(C)]
struct FlMethodCodec(c_void);
#[repr(C)]
struct FlMethodChannel(c_void);
#[repr(C)]
struct FlMethodCall(c_void);
#[repr(C)]
struct FlMethodResponse(c_void);
#[repr(C)]
struct FlValue(c_void);

#[repr(C)]
struct GdkRgba {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

struct FlutterApi {
    _library: Library,
    dart_project_new: unsafe extern "C" fn() -> *mut FlDartProject,
    dart_project_set_enable_impeller: unsafe extern "C" fn(*mut FlDartProject, i32),
    view_new: unsafe extern "C" fn(*mut FlDartProject) -> *mut FlView,
    view_set_background_color: unsafe extern "C" fn(*mut FlView, *const GdkRgba),
    registry_get_registrar:
        unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut FlPluginRegistrar,
    registrar_get_messenger: unsafe extern "C" fn(*mut FlPluginRegistrar) -> *mut FlBinaryMessenger,
    standard_method_codec_new: unsafe extern "C" fn() -> *mut FlMethodCodec,
    method_channel_new: unsafe extern "C" fn(
        *mut FlBinaryMessenger,
        *const c_char,
        *mut FlMethodCodec,
    ) -> *mut FlMethodChannel,
    method_channel_set_handler: unsafe extern "C" fn(
        *mut FlMethodChannel,
        Option<unsafe extern "C" fn(*mut FlMethodChannel, *mut FlMethodCall, *mut c_void)>,
        *mut c_void,
        Option<unsafe extern "C" fn(*mut c_void)>,
    ),
    method_channel_invoke: unsafe extern "C" fn(
        *mut FlMethodChannel,
        *const c_char,
        *mut FlValue,
        *mut c_void,
        Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
        *mut c_void,
    ),
    method_call_get_name: unsafe extern "C" fn(*mut FlMethodCall) -> *const c_char,
    method_call_get_args: unsafe extern "C" fn(*mut FlMethodCall) -> *mut FlValue,
    method_call_respond: unsafe extern "C" fn(
        *mut FlMethodCall,
        *mut FlMethodResponse,
        *mut *mut glib::ffi::GError,
    ) -> i32,
    method_success_response_new: unsafe extern "C" fn(*mut FlValue) -> *mut FlMethodResponse,
    method_not_implemented_response_new: unsafe extern "C" fn() -> *mut FlMethodResponse,
    value_new_bool: unsafe extern "C" fn(i32) -> *mut FlValue,
    value_new_string: unsafe extern "C" fn(*const c_char) -> *mut FlValue,
    value_new_null: unsafe extern "C" fn() -> *mut FlValue,
    value_unref: unsafe extern "C" fn(*mut FlValue),
    value_lookup_string: unsafe extern "C" fn(*mut FlValue, *const c_char) -> *mut FlValue,
    value_get_string: unsafe extern "C" fn(*mut FlValue) -> *const c_char,
    value_get_length: unsafe extern "C" fn(*mut FlValue) -> usize,
    value_get_list_value: unsafe extern "C" fn(*mut FlValue, usize) -> *mut FlValue,
}

impl FlutterApi {
    unsafe fn load(path: &std::path::Path) -> Result<Self> {
        let library = Library::new(path)
            .with_context(|| format!("could not load Flutter engine at {}", path.display()))?;
        macro_rules! symbol {
            ($name:literal, $ty:ty) => {
                *library
                    .get::<$ty>(concat!($name, "\0").as_bytes())
                    .with_context(|| format!("Flutter engine is missing symbol {}", $name))?
            };
        }

        Ok(Self {
            dart_project_new: symbol!(
                "fl_dart_project_new",
                unsafe extern "C" fn() -> *mut FlDartProject
            ),
            dart_project_set_enable_impeller: symbol!(
                "fl_dart_project_set_enable_impeller",
                unsafe extern "C" fn(*mut FlDartProject, i32)
            ),
            view_new: symbol!(
                "fl_view_new",
                unsafe extern "C" fn(*mut FlDartProject) -> *mut FlView
            ),
            view_set_background_color: symbol!(
                "fl_view_set_background_color",
                unsafe extern "C" fn(*mut FlView, *const GdkRgba)
            ),
            registry_get_registrar: symbol!(
                "fl_plugin_registry_get_registrar_for_plugin",
                unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut FlPluginRegistrar
            ),
            registrar_get_messenger: symbol!(
                "fl_plugin_registrar_get_messenger",
                unsafe extern "C" fn(*mut FlPluginRegistrar) -> *mut FlBinaryMessenger
            ),
            standard_method_codec_new: symbol!(
                "fl_standard_method_codec_new",
                unsafe extern "C" fn() -> *mut FlMethodCodec
            ),
            method_channel_new: symbol!(
                "fl_method_channel_new",
                unsafe extern "C" fn(
                    *mut FlBinaryMessenger,
                    *const c_char,
                    *mut FlMethodCodec,
                ) -> *mut FlMethodChannel
            ),
            method_channel_set_handler: symbol!(
                "fl_method_channel_set_method_call_handler",
                unsafe extern "C" fn(
                    *mut FlMethodChannel,
                    Option<
                        unsafe extern "C" fn(*mut FlMethodChannel, *mut FlMethodCall, *mut c_void),
                    >,
                    *mut c_void,
                    Option<unsafe extern "C" fn(*mut c_void)>,
                )
            ),
            method_channel_invoke: symbol!(
                "fl_method_channel_invoke_method",
                unsafe extern "C" fn(
                    *mut FlMethodChannel,
                    *const c_char,
                    *mut FlValue,
                    *mut c_void,
                    Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
                    *mut c_void,
                )
            ),
            method_call_get_name: symbol!(
                "fl_method_call_get_name",
                unsafe extern "C" fn(*mut FlMethodCall) -> *const c_char
            ),
            method_call_get_args: symbol!(
                "fl_method_call_get_args",
                unsafe extern "C" fn(*mut FlMethodCall) -> *mut FlValue
            ),
            method_call_respond: symbol!(
                "fl_method_call_respond",
                unsafe extern "C" fn(
                    *mut FlMethodCall,
                    *mut FlMethodResponse,
                    *mut *mut glib::ffi::GError,
                ) -> i32
            ),
            method_success_response_new: symbol!(
                "fl_method_success_response_new",
                unsafe extern "C" fn(*mut FlValue) -> *mut FlMethodResponse
            ),
            method_not_implemented_response_new: symbol!(
                "fl_method_not_implemented_response_new",
                unsafe extern "C" fn() -> *mut FlMethodResponse
            ),
            value_new_bool: symbol!(
                "fl_value_new_bool",
                unsafe extern "C" fn(i32) -> *mut FlValue
            ),
            value_new_string: symbol!(
                "fl_value_new_string",
                unsafe extern "C" fn(*const c_char) -> *mut FlValue
            ),
            value_new_null: symbol!("fl_value_new_null", unsafe extern "C" fn() -> *mut FlValue),
            value_unref: symbol!("fl_value_unref", unsafe extern "C" fn(*mut FlValue)),
            value_lookup_string: symbol!(
                "fl_value_lookup_string",
                unsafe extern "C" fn(*mut FlValue, *const c_char) -> *mut FlValue
            ),
            value_get_string: symbol!(
                "fl_value_get_string",
                unsafe extern "C" fn(*mut FlValue) -> *const c_char
            ),
            value_get_length: symbol!(
                "fl_value_get_length",
                unsafe extern "C" fn(*mut FlValue) -> usize
            ),
            value_get_list_value: symbol!(
                "fl_value_get_list_value",
                unsafe extern "C" fn(*mut FlValue, usize) -> *mut FlValue
            ),
            _library: library,
        })
    }

    unsafe fn register_channel(
        &'static self,
        view: *mut FlView,
        name: &str,
        state: &Rc<RefCell<RunnerState>>,
        kind: ChannelKind,
    ) -> Result<*mut FlMethodChannel> {
        let name = CString::new(name)?;
        let registrar = (self.registry_get_registrar)(view.cast(), name.as_ptr());
        if registrar.is_null() {
            bail!(
                "Flutter did not provide a plugin registrar for {}",
                name.to_string_lossy()
            );
        }
        let messenger = (self.registrar_get_messenger)(registrar);
        let codec = (self.standard_method_codec_new)();
        let channel = (self.method_channel_new)(messenger, name.as_ptr(), codec);
        if channel.is_null() {
            glib::gobject_ffi::g_object_unref(registrar.cast());
            glib::gobject_ffi::g_object_unref(codec.cast());
            bail!("could not create Flutter method channel");
        }
        let data = Box::into_raw(Box::new(HandlerData {
            state: Rc::downgrade(state),
            kind,
        })) as *mut c_void;
        (self.method_channel_set_handler)(
            channel,
            Some(method_call_handler),
            data,
            Some(drop_handler_data),
        );
        glib::gobject_ffi::g_object_unref(registrar.cast());
        glib::gobject_ffi::g_object_unref(codec.cast());
        Ok(channel)
    }

    unsafe fn invoke_string(&self, channel: *mut FlMethodChannel, method: &str, value: &str) {
        if channel.is_null() {
            return;
        }
        let Ok(method) = CString::new(method) else {
            return;
        };
        let Ok(value) = CString::new(value) else {
            return;
        };
        let args = (self.value_new_string)(value.as_ptr());
        (self.method_channel_invoke)(
            channel,
            method.as_ptr(),
            args,
            std::ptr::null_mut(),
            None,
            std::ptr::null_mut(),
        );
        (self.value_unref)(args);
    }

    unsafe fn invoke_bool(&self, channel: *mut FlMethodChannel, method: &str, value: bool) {
        if channel.is_null() {
            return;
        }
        let Ok(method) = CString::new(method) else {
            return;
        };
        let args = (self.value_new_bool)(i32::from(value));
        (self.method_channel_invoke)(
            channel,
            method.as_ptr(),
            args,
            std::ptr::null_mut(),
            None,
            std::ptr::null_mut(),
        );
        (self.value_unref)(args);
    }
}

#[derive(Clone, Copy)]
enum ChannelKind {
    Window,
    Chrome,
    FilePicker,
    OutboundOnly,
}

struct RunnerState {
    api: &'static FlutterApi,
    window: gtk::ApplicationWindow,
    window_channel: *mut FlMethodChannel,
    chrome_channel: *mut FlMethodChannel,
    file_open_channel: *mut FlMethodChannel,
    _file_picker_channel: *mut FlMethodChannel,
    file_open_ready: bool,
    pending_open_files: Vec<PathBuf>,
    close_allowed: bool,
    fullscreen_requested: bool,
    last_press: (i32, i32, u32),
}

struct HandlerData {
    state: Weak<RefCell<RunnerState>>,
    kind: ChannelKind,
}

unsafe extern "C" fn drop_handler_data(data: *mut c_void) {
    if !data.is_null() {
        drop(Box::from_raw(data as *mut HandlerData));
    }
}

unsafe extern "C" fn method_call_handler(
    _channel: *mut FlMethodChannel,
    call: *mut FlMethodCall,
    user_data: *mut c_void,
) {
    if user_data.is_null() || call.is_null() {
        return;
    }

    let handler = &*(user_data as *const HandlerData);
    let Some(shared_state) = handler.state.upgrade() else {
        return;
    };
    let (api, window, window_channel, chrome_channel, file_open_channel) = {
        let state = shared_state.borrow();
        (
            state.api,
            state.window.clone(),
            state.window_channel,
            state.chrome_channel,
            state.file_open_channel,
        )
    };

    let name_ptr = (api.method_call_get_name)(call);
    if name_ptr.is_null() {
        return;
    }
    let method = CStr::from_ptr(name_ptr).to_string_lossy();
    let args = (api.method_call_get_args)(call);

    // GTK's synchronous FileChooserDialog::run() starts a nested GLib event
    // loop. Do not hold the RefCell borrow while it is open: window/focus
    // signals can be dispatched by that nested loop and borrow the runner state.
    if let ChannelKind::FilePicker = handler.kind {
        let result = match method.as_ref() {
            "pickFile" => choose_file(&window, args, api, false),
            "saveFile" => choose_file(&window, args, api, true),
            _ => None,
        };
        respond(api, call, result);
        return;
    }

    let result = match handler.kind {
        ChannelKind::Window => match method.as_ref() {
            "isFullscreen" => Some((api.value_new_bool)(i32::from({
                let state = shared_state.borrow();
                state.fullscreen_requested || is_fullscreen(&window)
            }))),
            "toggleFullscreen" => {
                let currently_fullscreen = {
                    let state = shared_state.borrow();
                    state.fullscreen_requested || is_fullscreen(&window)
                };
                let fullscreen = !currently_fullscreen;
                shared_state.borrow_mut().fullscreen_requested = fullscreen;
                if fullscreen {
                    // Ask Flutter to remove the rounded-window inset first. The
                    // matching chrome-channel acknowledgement enters fullscreen
                    // only after Flutter has painted the edge-to-edge layout.
                    api.invoke_bool(chrome_channel, "setFlush", true);
                } else {
                    // If the request was cancelled before Flutter acknowledged
                    // the layout change, GTK may never emit a state event. Reset
                    // the inset explicitly in that case.
                    if !is_fullscreen(&window) {
                        api.invoke_bool(chrome_channel, "setFlush", false);
                    }
                    // Otherwise keep the inset disabled until GTK confirms exit.
                    window.unfullscreen();
                }
                Some((api.value_new_null)())
            }
            "startDragging" => {
                let (x, y, time) = shared_state.borrow().last_press;
                window.begin_move_drag(1, x, y, time);
                Some((api.value_new_null)())
            }
            "minimize" => {
                window.iconify();
                Some((api.value_new_null)())
            }
            "requestClose" | "close" => {
                api.invoke_string(window_channel, "onCloseRequested", "");
                Some((api.value_new_null)())
            }
            "allowClose" | "destroy" => {
                shared_state.borrow_mut().close_allowed = true;
                // Finish the method-channel response before destroying the
                // Flutter view and its registered channels.
                glib::idle_add_local_once(move || window.close());
                Some((api.value_new_null)())
            }
            "show" | "focus" => {
                window.show_all();
                window.present();
                Some((api.value_new_null)())
            }
            "hide" => {
                window.hide();
                Some((api.value_new_null)())
            }
            _ => None,
        },
        ChannelKind::Chrome => match method.as_ref() {
            "getFlush" => Some((api.value_new_bool)(i32::from(is_edge_to_edge(&window)))),
            "fullscreenLayoutReady" => {
                let should_enter_fullscreen = {
                    let state = shared_state.borrow();
                    state.fullscreen_requested && !is_fullscreen(&window)
                };
                if should_enter_fullscreen {
                    window.fullscreen();
                }
                Some((api.value_new_null)())
            }
            _ => None,
        },
        ChannelKind::OutboundOnly => {
            let pending = if method.as_ref() == "ready" {
                let mut state = shared_state.borrow_mut();
                state.file_open_ready = true;
                std::mem::take(&mut state.pending_open_files)
            } else {
                Vec::new()
            };
            respond(api, call, Some((api.value_new_null)()));
            for path in pending {
                if let Some(path) = path.to_str() {
                    api.invoke_string(file_open_channel, "openFile", path);
                }
            }
            return;
        }
        ChannelKind::FilePicker => unreachable!("file picker is handled before the match"),
    };

    respond(api, call, result);
}

unsafe fn respond(api: &'static FlutterApi, call: *mut FlMethodCall, value: Option<*mut FlValue>) {
    let response = match value {
        Some(value) => {
            let response = (api.method_success_response_new)(value);
            (api.value_unref)(value);
            response
        }
        None => (api.method_not_implemented_response_new)(),
    };
    let mut error: *mut glib::ffi::GError = std::ptr::null_mut();
    let succeeded = (api.method_call_respond)(call, response, &mut error);
    glib::gobject_ffi::g_object_unref(response.cast());
    if succeeded == 0 && !error.is_null() {
        glib::ffi::g_error_free(error);
    }
}

unsafe fn value_string(api: &FlutterApi, args: *mut FlValue, key: &str) -> Option<String> {
    if args.is_null() {
        return None;
    }
    let key = CString::new(key).ok()?;
    let value = (api.value_lookup_string)(args, key.as_ptr());
    if value.is_null() {
        return None;
    }
    let raw = (api.value_get_string)(value);
    if raw.is_null() {
        return None;
    }
    Some(CStr::from_ptr(raw).to_string_lossy().into_owned())
}

unsafe fn value_string_list(api: &FlutterApi, args: *mut FlValue, key: &str) -> Vec<String> {
    if args.is_null() {
        return Vec::new();
    }
    let Ok(key) = CString::new(key) else {
        return Vec::new();
    };
    let list = (api.value_lookup_string)(args, key.as_ptr());
    if list.is_null() {
        return Vec::new();
    }
    (0..(api.value_get_length)(list))
        .filter_map(|index| {
            let value = (api.value_get_list_value)(list, index);
            if value.is_null() {
                return None;
            }
            let raw = (api.value_get_string)(value);
            if raw.is_null() {
                return None;
            }
            Some(CStr::from_ptr(raw).to_string_lossy().into_owned())
        })
        .collect()
}

unsafe fn choose_file(
    parent: &gtk::ApplicationWindow,
    args: *mut FlValue,
    api: &'static FlutterApi,
    save: bool,
) -> Option<*mut FlValue> {
    let title = value_string(api, args, "title").unwrap_or_else(|| {
        if save {
            "Save file".into()
        } else {
            "Open file".into()
        }
    });
    let suggested_name = value_string(api, args, "fileName");
    let initial_directory = value_string(api, args, "initialDirectory");
    let extensions = value_string_list(api, args, "extensions");

    let action = if save {
        gtk::FileChooserAction::Save
    } else {
        gtk::FileChooserAction::Open
    };
    let accept_label = if save { "Save" } else { "Open" };
    let dialog = gtk::FileChooserDialog::with_buttons(
        Some(&title),
        Some(parent),
        action,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            (accept_label, gtk::ResponseType::Accept),
        ],
    );
    dialog.set_modal(true);
    dialog.set_select_multiple(false);
    if save {
        dialog.set_do_overwrite_confirmation(true);
    }
    if let Some(folder) = initial_directory {
        let _ = dialog.set_current_folder(std::path::Path::new(&folder));
    }
    if let Some(name) = suggested_name.as_deref() {
        dialog.set_current_name(name);
    }
    if !extensions.is_empty() {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Supported files"));
        for extension in extensions {
            filter.add_pattern(&format!("*.{}", extension.trim_start_matches('.')));
        }
        dialog.add_filter(filter);
    }

    let selected = if dialog.run() == gtk::ResponseType::Accept {
        dialog.filename()
    } else {
        None
    };
    dialog.destroy();
    match selected {
        Some(path) => CString::new(path.to_string_lossy().as_bytes())
            .ok()
            .map(|path| (api.value_new_string)(path.as_ptr())),
        None => Some((api.value_new_null)()),
    }
}

fn emit_bool(
    state: &Rc<RefCell<RunnerState>>,
    channel: *mut FlMethodChannel,
    method: &str,
    value: bool,
) {
    let api = state.borrow().api;
    unsafe {
        api.invoke_bool(channel, method, value);
    }
}

fn is_fullscreen(window: &gtk::ApplicationWindow) -> bool {
    window
        .window()
        .map(|gdk_window| gdk_window.state().contains(gdk::WindowState::FULLSCREEN))
        .unwrap_or(false)
}

fn is_edge_to_edge(window: &gtk::ApplicationWindow) -> bool {
    window.is_maximized() || is_fullscreen(window)
}

fn create_window(
    application: &gtk::Application,
    api: &'static FlutterApi,
    pending_files: &Rc<RefCell<Vec<PathBuf>>>,
) -> Result<Rc<RefCell<RunnerState>>> {
    let window = gtk::ApplicationWindow::new(application);
    window.set_title("Aqloss");
    window.set_default_size(1280, 720);
    window.set_resizable(true);
    window.set_size_request(800, 600);
    window.set_decorated(false);
    if let Some(screen) = gdk::Screen::default() {
        if screen.is_composited() {
            if let Some(visual) = screen.rgba_visual() {
                window.set_visual(Some(&visual));
            }
        }
    }
    window.set_icon_name(Some(APP_ID));

    let project = unsafe { (api.dart_project_new)() };
    if project.is_null() {
        bail!("Flutter could not create the Dart project");
    }
    unsafe {
        (api.dart_project_set_enable_impeller)(project, 0);
    }

    let view_ptr = unsafe { (api.view_new)(project) };
    unsafe {
        glib::gobject_ffi::g_object_unref(project.cast());
    }
    if view_ptr.is_null() {
        bail!("Flutter could not create its Linux view");
    }

    // Keep the Flutter surface transparent so the rounded app shell is not
    // painted over by GTK's default window background.
    let css = gtk::CssProvider::new();
    css.load_from_data(
        b"window,window>*{background-color:transparent;box-shadow:none;border:none;}",
    )
    .context("could not load transparent-window GTK styling")?;
    window
        .style_context()
        .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let transparent = GdkRgba {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.0,
    };
    unsafe {
        (api.view_set_background_color)(view_ptr, &transparent);
    }

    let view: gtk::Widget = unsafe { from_glib_full(view_ptr.cast()) };
    window.add(&view);
    let state = Rc::new(RefCell::new(RunnerState {
        api,
        window: window.clone(),
        window_channel: std::ptr::null_mut(),
        chrome_channel: std::ptr::null_mut(),
        file_open_channel: std::ptr::null_mut(),
        _file_picker_channel: std::ptr::null_mut(),
        file_open_ready: false,
        pending_open_files: Vec::new(),
        close_allowed: false,
        fullscreen_requested: false,
        last_press: (0, 0, 0),
    }));

    let (window_channel, chrome_channel, file_open_channel, file_picker_channel) = unsafe {
        let window_channel =
            api.register_channel(view_ptr, WINDOW_CHANNEL, &state, ChannelKind::Window)?;
        let chrome_channel =
            api.register_channel(view_ptr, CHROME_CHANNEL, &state, ChannelKind::Chrome)?;
        let file_open_channel = api.register_channel(
            view_ptr,
            FILE_OPEN_CHANNEL,
            &state,
            ChannelKind::OutboundOnly,
        )?;
        let file_picker_channel = api.register_channel(
            view_ptr,
            FILE_PICKER_CHANNEL,
            &state,
            ChannelKind::FilePicker,
        )?;
        (
            window_channel,
            chrome_channel,
            file_open_channel,
            file_picker_channel,
        )
    };
    {
        let mut current = state.borrow_mut();
        current.window_channel = window_channel;
        current.chrome_channel = chrome_channel;
        current.file_open_channel = file_open_channel;
        current._file_picker_channel = file_picker_channel;
    }

    let click_state = Rc::clone(&state);
    window.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
    window.connect_button_press_event(move |_, event| {
        if event.button() == 1 {
            if let Some((x, y)) = event.root_coords() {
                click_state.borrow_mut().last_press = (x as i32, y as i32, event.time());
            }
        }
        false.into()
    });

    let state_for_delete = Rc::clone(&state);
    window.connect_delete_event(move |_, _| {
        let mut state = state_for_delete.borrow_mut();
        if state.close_allowed {
            return glib::Propagation::Proceed;
        }
        unsafe {
            state
                .api
                .invoke_string(state.window_channel, "onCloseRequested", "");
        }
        glib::Propagation::Stop
    });

    let state_for_resize = Rc::clone(&state);
    window.connect_configure_event(move |window, _| {
        let state = state_for_resize.borrow();
        let flush = state.fullscreen_requested || is_edge_to_edge(window);
        let channel = state.chrome_channel;
        drop(state);
        emit_bool(&state_for_resize, channel, "setFlush", flush);
        false
    });

    let state_for_window = Rc::clone(&state);
    window.connect_window_state_event(move |_window, event| {
        let new_state = event.new_window_state();
        let fullscreen = new_state.contains(gdk::WindowState::FULLSCREEN);
        let edge_to_edge = fullscreen || new_state.contains(gdk::WindowState::MAXIMIZED);
        let (api, window_channel, chrome_channel) = {
            let mut state = state_for_window.borrow_mut();
            state.fullscreen_requested = fullscreen;
            (state.api, state.window_channel, state.chrome_channel)
        };
        unsafe {
            api.invoke_bool(window_channel, "onFullscreenChanged", fullscreen);
            api.invoke_bool(chrome_channel, "setFlush", edge_to_edge);
        }
        glib::Propagation::Proceed
    });

    let state_for_focus = Rc::clone(&state);
    window.connect_focus_in_event(move |_, _| {
        let (api, channel) = {
            let state = state_for_focus.borrow();
            (state.api, state.window_channel)
        };
        unsafe {
            api.invoke_string(channel, "onFocus", "");
        }
        glib::Propagation::Proceed
    });

    window.show_all();
    window.present();
    let initial_edge_to_edge = is_edge_to_edge(&window);
    state.borrow_mut().fullscreen_requested = is_fullscreen(&window);
    emit_bool(&state, chrome_channel, "setFlush", initial_edge_to_edge);

    let queued = std::mem::take(&mut *pending_files.borrow_mut());
    for path in queued {
        send_open_file(&state, &path);
    }

    Ok(state)
}

fn send_open_file(state: &Rc<RefCell<RunnerState>>, path: &std::path::Path) {
    let Some(path_text) = path.to_str() else {
        return;
    };
    let mut state = state.borrow_mut();
    if !state.file_open_ready {
        state.pending_open_files.push(path.to_path_buf());
        return;
    }
    let api = state.api;
    let channel = state.file_open_channel;
    drop(state);
    unsafe {
        api.invoke_string(channel, "openFile", path_text);
    }
}

fn find_engine_library(executable_dir: &std::path::Path) -> Result<PathBuf> {
    let bundled = executable_dir.join("lib/libflutter_linux_gtk.so");
    if bundled.is_file() {
        return Ok(bundled);
    }
    let from_env = std::env::var_os("AQLOSS_FLUTTER_ENGINE")
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    from_env.context(
        "libflutter_linux_gtk.so is missing from the bundle; run `cargo run --release -- build`",
    )
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn renderer_from_hw_accel_preference(preference: Option<&str>) -> &'static str {
    match preference.map(str::trim) {
        Some("0") => "software",
        _ => "opengl",
    }
}

fn apply_hw_accel_pref() {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".local/share"))
        });
    let preference = data_home.map(|path| path.join(APP_ID).join("hw_accel"));
    let stored_value = preference
        .and_then(|path| fs::read_to_string(path).ok());
    let renderer = renderer_from_hw_accel_preference(stored_value.as_deref());

    // FLUTTER_ENGINE_SWITCHES is only parsed by Flutter debug/profile engines.
    // The Linux embedder reads FLUTTER_LINUX_RENDERER in all build modes, so
    // use its renderer selector for release builds as well.
    std::env::set_var("FLUTTER_LINUX_RENDERER", renderer);
    eprintln!("Aqloss: using Flutter {renderer} renderer");
}

#[cfg(test)]
mod renderer_preference_tests {
    use super::renderer_from_hw_accel_preference;

    #[test]
    fn disabled_hardware_acceleration_selects_software_renderer() {
        assert_eq!(renderer_from_hw_accel_preference(Some("0\n")), "software");
        assert_eq!(renderer_from_hw_accel_preference(Some(" 0 ")), "software");
    }

    #[test]
    fn enabled_or_missing_hardware_acceleration_selects_opengl() {
        assert_eq!(renderer_from_hw_accel_preference(Some("1\n")), "opengl");
        assert_eq!(renderer_from_hw_accel_preference(None), "opengl");
        assert_eq!(renderer_from_hw_accel_preference(Some("invalid")), "opengl");
    }
}

fn isolate_fontconfig() -> Result<()> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let cache_root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".cache"));
    let app_cache = cache_root.join(APP_ID);
    let font_cache = app_cache.join("fontconfig");
    fs::create_dir_all(&font_cache)
        .with_context(|| format!("could not create {}", font_cache.display()))?;
    std::env::set_var("XDG_CACHE_HOME", &app_cache);

    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let config_dir = config_root.join(APP_ID).join("fontconfig");
    fs::create_dir_all(&config_dir)
        .with_context(|| format!("could not create {}", config_dir.display()))?;
    let config_path = config_dir.join("fonts.conf");
    let escaped_cache = escape_xml(&font_cache.to_string_lossy());
    let config = format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<fontconfig>\n  <include ignore_missing=\"yes\">/etc/fonts/fonts.conf</include>\n  <cachedir>{escaped_cache}</cachedir>\n  <selectfont><rejectfont><pattern><patelt name=\"fontwrapper\"><string>WOFF</string></patelt></pattern></rejectfont><rejectfont><glob>/usr/share/fonts/woff/*</glob></rejectfont><rejectfont><glob>/run/host/fonts/woff/*</glob></rejectfont></selectfont>\n</fontconfig>\n"
    );
    fs::write(&config_path, config)
        .with_context(|| format!("could not write {}", config_path.display()))?;
    std::env::set_var("FONTCONFIG_FILE", config_path);
    Ok(())
}

fn main() -> Result<()> {
    apply_hw_accel_pref();
    if let Err(error) = isolate_fontconfig() {
        eprintln!("Aqloss: could not isolate fontconfig cache: {error:#}");
    }
    let program_name = CString::new(APP_ID)?;
    unsafe {
        glib::ffi::g_set_prgname(program_name.as_ptr());
    }
    gtk::init().context("GTK initialization failed")?;
    let executable = std::env::current_exe().context("cannot resolve executable path")?;
    let executable = fs::canonicalize(&executable).unwrap_or(executable);
    let executable_dir = executable
        .parent()
        .context("executable has no parent directory")?;
    std::env::set_current_dir(executable_dir).with_context(|| {
        format!(
            "could not switch to application bundle {}",
            executable_dir.display()
        )
    })?;
    let engine_path = find_engine_library(executable_dir)?;
    let api: &'static FlutterApi = Box::leak(Box::new(unsafe { FlutterApi::load(&engine_path)? }));

    let application = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_OPEN);
    let state_slot: Rc<RefCell<Option<Rc<RefCell<RunnerState>>>>> = Rc::new(RefCell::new(None));
    let pending_files = Rc::new(RefCell::new(Vec::<PathBuf>::new()));

    let state_for_activate = Rc::clone(&state_slot);
    let pending_for_activate = Rc::clone(&pending_files);
    application.connect_activate(move |app| {
        if state_for_activate.borrow().is_some() {
            return;
        }
        match create_window(app, api, &pending_for_activate) {
            Ok(state) => *state_for_activate.borrow_mut() = Some(state),
            Err(error) => eprintln!("Aqloss: failed to create Flutter window: {error:#}"),
        }
    });

    let state_for_open = Rc::clone(&state_slot);
    let pending_for_open = Rc::clone(&pending_files);
    application.connect_open(move |app, files, _hint| {
        if state_for_open.borrow().is_none() {
            for file in files {
                if let Some(path) = file.path() {
                    pending_for_open.borrow_mut().push(path);
                }
            }
            app.activate();
            return;
        }
        if let Some(state) = state_for_open.borrow().as_ref() {
            for file in files {
                if let Some(path) = file.path() {
                    send_open_file(state, &path);
                }
            }
            state.borrow().window.present();
        }
    });

    let exit_code = application.run();
    if exit_code != glib::ExitCode::SUCCESS {
        bail!("GTK application exited with status {exit_code:?}");
    }
    Ok(())
}
