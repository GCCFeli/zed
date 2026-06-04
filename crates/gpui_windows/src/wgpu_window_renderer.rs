use std::sync::Arc;

use ::util::ResultExt;
use anyhow::Result;
use gpui::{GpuSpecs, PlatformAtlas, Scene, Size, DevicePixels, WindowBackgroundAppearance};

use crate::DirectXDevices;
use crate::directx_renderer::DirectXRenderer;

/// Routes `PlatformWindow` rendering calls to either the native D3D11 renderer
/// or (when the `wgpu` feature is enabled) a wgpu-backed renderer.
///
/// The `DirectX` arm is the default and is always present.  The `Wgpu` arm is
/// compiled only under `--features wgpu` and selected at runtime via
/// `GPUI_RENDERER=wgpu`; Phase 4 will flip the default.
pub(crate) enum WindowsRenderer {
    DirectX(DirectXRenderer),
    #[cfg(feature = "wgpu")]
    Wgpu {
        renderer: gpui_wgpu::WgpuRenderer,
        raw: crate::raw_window::RawWindow,
    },
}

impl WindowsRenderer {
    pub(crate) fn draw(
        &mut self,
        scene: &Scene,
        background: WindowBackgroundAppearance,
    ) {
        match self {
            WindowsRenderer::DirectX(renderer) => {
                renderer.draw(scene, background).log_err();
            }
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { renderer, raw } => {
                if renderer.device_lost() {
                    if let Err(err) = renderer.recover(raw) {
                        log::warn!("wgpu device recovery failed, will retry on next frame: {err}");
                    }
                    return;
                }
                renderer.draw(scene);
            }
        }
    }

    pub(crate) fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        match self {
            WindowsRenderer::DirectX(renderer) => renderer.sprite_atlas(),
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { renderer, .. } => renderer.sprite_atlas().clone(),
        }
    }

    pub(crate) fn gpu_specs(&self) -> Option<GpuSpecs> {
        match self {
            WindowsRenderer::DirectX(renderer) => renderer.gpu_specs().log_err(),
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { renderer, .. } => Some(renderer.gpu_specs()),
        }
    }

    /// Sets the external textures composited over the scene (wgpu renderer only).
    #[cfg(feature = "wgpu")]
    pub(crate) fn set_external_textures(
        &mut self,
        draws: Vec<gpui_wgpu::ExternalTextureDraw>,
    ) {
        if let WindowsRenderer::Wgpu { renderer, .. } = self {
            renderer.set_external_textures(draws);
        }
    }

    /// Returns the shared `wgpu` device/queue/adapter/instance when this is the
    /// wgpu renderer, so application code can drive another wgpu engine on the
    /// same device. `None` for the D3D11 renderer.
    #[cfg(feature = "wgpu")]
    pub(crate) fn shared_wgpu(&self) -> Option<gpui::SharedWgpu> {
        match self {
            WindowsRenderer::DirectX(_) => None,
            WindowsRenderer::Wgpu { renderer, .. } => {
                let (instance, adapter, device, queue, adapter_info) =
                    renderer.shared_handles()?;
                Some(gpui::SharedWgpu {
                    instance,
                    adapter,
                    device,
                    queue,
                    adapter_info,
                })
            }
        }
    }

    /// Resize the renderer's drawable surface.
    ///
    /// Returns an error only for the D3D11 path (where resize can fail with a
    /// device-removed error).  The wgpu path uses `update_drawable_size` which
    /// is infallible.
    pub(crate) fn resize(&mut self, new_size: Size<DevicePixels>) -> Result<()> {
        match self {
            WindowsRenderer::DirectX(renderer) => renderer.resize(new_size),
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { renderer, .. } => {
                renderer.update_drawable_size(new_size);
                Ok(())
            }
        }
    }

    /// Handle a GPU device-lost event.  Only meaningful for the D3D11 path;
    /// wgpu manages recovery internally via `device_lost()` / `recover()`.
    pub(crate) fn handle_device_lost(&mut self, directx_devices: &DirectXDevices) -> Result<()> {
        match self {
            WindowsRenderer::DirectX(renderer) => renderer.handle_device_lost(directx_devices),
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { .. } => {
                // wgpu recovery is handled inside draw() via device_lost()/recover().
                Ok(())
            }
        }
    }

    /// Re-enable drawing after a device-lost recovery so the next frame is
    /// rendered with fresh GPU resources.
    pub(crate) fn mark_drawable(&mut self) {
        match self {
            WindowsRenderer::DirectX(renderer) => renderer.mark_drawable(),
            #[cfg(feature = "wgpu")]
            WindowsRenderer::Wgpu { .. } => {
                // wgpu does not have a separate skip-draws flag; recovery is
                // handled inside draw() via device_lost()/recover().
            }
        }
    }
}
