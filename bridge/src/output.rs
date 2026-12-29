use trellis_render::FlatBatch;

// one texture to upload whole from its top row down, or to drop when it has no size
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TextureChange {
    pub m_id: u32,
    pub m_width: u32,
    pub m_height: u32,
    pub m_pixels: *const u8,
}

impl TextureChange {
    pub(crate) fn gone(id: u32) -> Self { Self { m_id: id, m_width: 0, m_height: 0, m_pixels: std::ptr::null() } }
}

// what one frame drew, pointers hold until the next frame
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct FrameOutput {
    pub m_positions: *const [f32; 3],
    pub m_boxes: *const [f32; 4],
    pub m_params: *const [f32; 4],
    pub m_clips: *const [f32; 4],
    pub m_colors: *const [u8; 4],
    pub m_batches: *const FlatBatch,
    pub m_textures: *const TextureChange,
    pub m_quads: i32,
    pub m_batchCount: i32,
    pub m_textureCount: i32,
    // left, top, width, height in pixels
    pub m_bounds: [f32; 4],
    // the picture differs from the last frame
    pub m_changed: i32,
    // something still moves
    pub m_again: i32,
    // the pointer is over the interface
    pub m_covered: i32,
    pub m_typing: i32,
    pub m_opened: i32,
    pub m_cursor: i32,
    // a keybind waits for its keys
    pub m_listening: i32,
}

impl Default for FrameOutput {
    fn default() -> Self {
        Self {
            m_positions: std::ptr::null(),
            m_boxes: std::ptr::null(),
            m_params: std::ptr::null(),
            m_clips: std::ptr::null(),
            m_colors: std::ptr::null(),
            m_batches: std::ptr::null(),
            m_textures: std::ptr::null(),
            m_quads: 0,
            m_batchCount: 0,
            m_textureCount: 0,
            m_bounds: [0.0; 4],
            m_changed: 0,
            m_again: 0,
            m_covered: 0,
            m_typing: 0,
            m_opened: 0,
            m_cursor: 0,
            m_listening: 0,
        }
    }
}
