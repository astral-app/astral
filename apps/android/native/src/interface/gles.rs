use std::ffi::{CStr, CString, c_char, c_float, c_int, c_uint, c_void};
use std::ptr::null;

const NONE: c_int = 0x3038;
const DISPLAY_CONFIG: [c_int; 13] = [
    0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3033, 4, 0x3040, 0x40, NONE,
];
const CONTEXT: [c_int; 3] = [0x3098, 3, NONE];
const WIDTH: c_int = 0x3057;
const HEIGHT: c_int = 0x3056;
const VERTEX_SHADER: c_uint = 0x8B31;
const FRAGMENT_SHADER: c_uint = 0x8B30;
const COMPILED: c_uint = 0x8B81;
const LINKED: c_uint = 0x8B82;
const UNIFORM_BUFFER: c_uint = 0x8A11;
const DYNAMIC_DRAW: c_uint = 0x88E8;
const TRIANGLES: c_uint = 4;
const LOG_LIMIT: usize = 512;

type Handle = *mut c_void;

macro_rules! functions {
    ($group:ident, $library:literal, $($field:ident = $symbol:literal: fn($($argument:ty),*) $(-> $answer:ty)?;)*) => {
        struct $group { $($field: unsafe extern "C" fn($($argument),*) $(-> $answer)?,)* }

        impl $group {
            fn load() -> Option<Self> {
                let library = unsafe { libc::dlopen($library.as_ptr(), libc::RTLD_NOW) };

                if library.is_null() {
                    return None;
                }

                Some(Self {
                    $($field: {
                        let symbol = unsafe { libc::dlsym(library, $symbol.as_ptr()) };

                        if symbol.is_null() {
                            return None;
                        }

                        unsafe { std::mem::transmute::<Handle, unsafe extern "C" fn($($argument),*) $(-> $answer)?>(symbol) }
                    },)*
                })
            }
        }
    };
}

functions! { Egl, c"libEGL.so",
    get_display = c"eglGetDisplay": fn(Handle) -> Handle;
    initialize = c"eglInitialize": fn(Handle, *mut c_int, *mut c_int) -> c_uint;
    choose_config = c"eglChooseConfig": fn(Handle, *const c_int, *mut Handle, c_int, *mut c_int) -> c_uint;
    create_context = c"eglCreateContext": fn(Handle, Handle, Handle, *const c_int) -> Handle;
    create_surface = c"eglCreateWindowSurface": fn(Handle, Handle, Handle, *const c_int) -> Handle;
    make_current = c"eglMakeCurrent": fn(Handle, Handle, Handle, Handle) -> c_uint;
    query_surface = c"eglQuerySurface": fn(Handle, Handle, c_int, *mut c_int) -> c_uint;
    swap = c"eglSwapBuffers": fn(Handle, Handle) -> c_uint;
    destroy_surface = c"eglDestroySurface": fn(Handle, Handle) -> c_uint;
    destroy_context = c"eglDestroyContext": fn(Handle, Handle) -> c_uint;
}

functions! { Gl, c"libGLESv3.so",
    create_shader = c"glCreateShader": fn(c_uint) -> c_uint;
    shader_source = c"glShaderSource": fn(c_uint, c_int, *const *const c_char, *const c_int);
    compile_shader = c"glCompileShader": fn(c_uint);
    shader_fact = c"glGetShaderiv": fn(c_uint, c_uint, *mut c_int);
    shader_log = c"glGetShaderInfoLog": fn(c_uint, c_int, *mut c_int, *mut c_char);
    create_program = c"glCreateProgram": fn() -> c_uint;
    attach_shader = c"glAttachShader": fn(c_uint, c_uint);
    link_program = c"glLinkProgram": fn(c_uint);
    program_fact = c"glGetProgramiv": fn(c_uint, c_uint, *mut c_int);
    use_program = c"glUseProgram": fn(c_uint);
    uniform_block_binding = c"glUniformBlockBinding": fn(c_uint, c_uint, c_uint);
    generate_buffers = c"glGenBuffers": fn(c_int, *mut c_uint);
    bind_buffer_base = c"glBindBufferBase": fn(c_uint, c_uint, c_uint);
    buffer_data = c"glBufferData": fn(c_uint, isize, *const c_void, c_uint);
    viewport = c"glViewport": fn(c_int, c_int, c_int, c_int);
    draw_arrays = c"glDrawArrays": fn(c_uint, c_int, c_int);
}

/// A window a shader is drawn into. It belongs to the thread that made it.
pub struct Canvas {
    egl: Egl,
    gl: Gl,
    display: Handle,
    context: Handle,
    surface: Handle,
}

impl Canvas {
    /// Compiles both programs for a window, or says what the graphics driver refused.
    pub fn new(window: Handle, corners: &str, points: &str) -> Result<Self, String> {
        let egl = Egl::load().ok_or("this phone has no EGL")?;
        let gl = Gl::load().ok_or("this phone has no OpenGL ES 3")?;
        let null_handle: Handle = std::ptr::null_mut();
        let display = unsafe { (egl.get_display)(null_handle) };
        let (mut config, mut found) = (null_handle, 0);

        let ready = unsafe {
            (egl.initialize)(display, std::ptr::null_mut(), std::ptr::null_mut()) != 0
                && (egl.choose_config)(
                    display,
                    DISPLAY_CONFIG.as_ptr(),
                    &raw mut config,
                    1,
                    &raw mut found,
                ) != 0
        };

        if !ready || found == 0 {
            return Err("the display takes no OpenGL ES 3 picture".to_owned());
        }

        let context =
            unsafe { (egl.create_context)(display, config, null_handle, CONTEXT.as_ptr()) };
        let surface = unsafe { (egl.create_surface)(display, config, window, null()) };
        let canvas = Self {
            egl,
            gl,
            display,
            context,
            surface,
        };

        if context.is_null()
            || surface.is_null()
            || unsafe { (canvas.egl.make_current)(display, surface, surface, context) } == 0
        {
            return Err("the window takes no picture".to_owned());
        }

        canvas.link(corners, points)?;

        Ok(canvas)
    }

    fn compile(&self, kind: c_uint, source: &str) -> Result<c_uint, String> {
        let source = CString::new(source).map_err(|error| error.to_string())?;
        let text = source.as_ptr();
        let mut compiled = 0;
        let shader = unsafe {
            let shader = (self.gl.create_shader)(kind);
            (self.gl.shader_source)(shader, 1, &raw const text, null());
            (self.gl.compile_shader)(shader);
            (self.gl.shader_fact)(shader, COMPILED, &raw mut compiled);
            shader
        };

        if compiled != 0 {
            return Ok(shader);
        }

        let mut log = [0 as c_char; LOG_LIMIT];
        unsafe {
            (self.gl.shader_log)(
                shader,
                LOG_LIMIT as c_int,
                std::ptr::null_mut(),
                log.as_mut_ptr(),
            );
        }

        Err(unsafe { CStr::from_ptr(log.as_ptr()) }
            .to_string_lossy()
            .into_owned())
    }

    fn link(&self, corners: &str, points: &str) -> Result<(), String> {
        let shaders = [
            self.compile(VERTEX_SHADER, corners)?,
            self.compile(FRAGMENT_SHADER, points)?,
        ];
        let (mut linked, mut buffer) = (0, 0);

        unsafe {
            let program = (self.gl.create_program)();

            for shader in shaders {
                (self.gl.attach_shader)(program, shader);
            }

            (self.gl.link_program)(program);
            (self.gl.program_fact)(program, LINKED, &raw mut linked);

            if linked == 0 {
                return Err("both halves of the shader don't fit together".to_owned());
            }

            (self.gl.use_program)(program);
            (self.gl.uniform_block_binding)(program, 0, 0);
            (self.gl.generate_buffers)(1, &raw mut buffer);
            (self.gl.bind_buffer_base)(UNIFORM_BUFFER, 0, buffer);
        }

        Ok(())
    }

    fn side(&self, which: c_int) -> c_int {
        let mut length = 0;
        unsafe { (self.egl.query_surface)(self.display, self.surface, which, &raw mut length) };

        length
    }

    /// Draws one picture; `false` once the window is gone.
    pub fn draw(&self, inputs: &[c_float]) -> bool {
        unsafe {
            (self.gl.viewport)(0, 0, self.side(WIDTH), self.side(HEIGHT));
            (self.gl.buffer_data)(
                UNIFORM_BUFFER,
                size_of_val(inputs) as isize,
                inputs.as_ptr().cast(),
                DYNAMIC_DRAW,
            );
            (self.gl.draw_arrays)(TRIANGLES, 0, 3);
            (self.egl.swap)(self.display, self.surface) != 0
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        let nothing = std::ptr::null_mut();

        unsafe {
            (self.egl.make_current)(self.display, nothing, nothing, nothing);

            if !self.surface.is_null() {
                (self.egl.destroy_surface)(self.display, self.surface);
            }

            if !self.context.is_null() {
                (self.egl.destroy_context)(self.display, self.context);
            }
        }
    }
}
