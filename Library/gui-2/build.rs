// Compiles the library's shaders to DXIL at build time.

use std::path::Path;

fn main() {
    for name in ["Pixels", "Pointer"] {
        shader_compiler::build_vertex_and_pixel(&Path::new("Shaders").join(format!("{name}.hlsl")), &["-O3", "-WX"], name);
    }
}
