use std::slice;

use anyhow::{Context as _, Result};
use gpui::{
    Background, BorderStyle, Bounds, ContentMask, Corners, Edges, Quad, ScaledPixels, black, point,
    size,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_VIEWPORT, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView,
};

use crate::directx_renderer::{
    DirectXGlobalElements, DirectXRenderPipelines, DirectXRenderer, GlobalParams,
};

struct Target<'a> {
    device: &'a ID3D11Device,
    context: &'a ID3D11DeviceContext,
    view: &'a Option<ID3D11RenderTargetView>,
    viewport: D3D11_VIEWPORT,
}

pub(crate) fn smooth(renderer: &mut DirectXRenderer, radius: f32) -> Result<()> {
    if radius <= 0.0 {
        return Ok(());
    }
    let devices = renderer.devices.as_ref().context("devices missing")?;
    let resources = renderer.resources.as_ref().context("resources missing")?;
    erase_corners(
        &Target {
            device: &devices.device,
            context: &devices.device_context,
            view: &resources.render_target_view,
            viewport: resources.viewport,
        },
        &renderer.globals,
        &mut renderer.pipelines,
        radius,
    )
}

fn corner_quads(width: f32, height: f32, radius: f32) -> [Quad; 4] {
    let border = ScaledPixels(radius);
    let bounds = Bounds::new(
        point(ScaledPixels(-radius), ScaledPixels(-radius)),
        size(
            ScaledPixels(width + 2.0 * radius),
            ScaledPixels(height + 2.0 * radius),
        ),
    );
    let corner = size(ScaledPixels(radius), ScaledPixels(radius));
    [
        (0.0, 0.0),
        (width - radius, 0.0),
        (0.0, height - radius),
        (width - radius, height - radius),
    ]
    .map(|(x, y)| Quad {
        order: 0,
        border_style: BorderStyle::Solid,
        bounds,
        content_mask: ContentMask {
            bounds: Bounds::new(point(ScaledPixels(x), ScaledPixels(y)), corner),
        },
        background: Background::default(),
        border_color: black(),
        corner_radii: Corners::all(ScaledPixels(2.0 * radius)),
        border_widths: Edges::all(border),
    })
}

fn erase_corners(
    target: &Target<'_>,
    globals: &DirectXGlobalElements,
    pipelines: &mut DirectXRenderPipelines,
    radius: f32,
) -> Result<()> {
    let (width, height) = (target.viewport.Width, target.viewport.Height);
    if width < 2.0 * radius || height < 2.0 * radius {
        return Ok(());
    }
    let context = target.context;
    crate::fast::globals::write_globals(
        globals,
        context,
        &[GlobalParams {
            viewport_size: [width, height],
            ..Default::default()
        }],
    )?;
    let erases = &mut pipelines.window_corner_erases;
    let quads = corner_quads(width, height, radius);
    erases.update_buffer(target.device, context, &quads)?;
    unsafe {
        context.OMSetRenderTargets(Some(slice::from_ref(target.view)), None);
        context.RSSetState(&globals.rasterizer);
        context.RSSetViewports(Some(slice::from_ref(&target.viewport)));
        context.VSSetConstantBuffers(0, Some(slice::from_ref(&globals.global_params_buffer)));
        context.VSSetConstantBuffers(1, Some(slice::from_ref(&globals.batch_params_buffer)));
        context.PSSetConstantBuffers(0, Some(slice::from_ref(&globals.global_params_buffer)));
    }
    let batch_params = globals
        .batch_params_buffer
        .as_ref()
        .context("batch params buffer missing")?;
    erases.draw_range(context, batch_params, 0, quads.len() as u32)
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::{
        Direct3D11::{
            D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
            D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
            D3D11_USAGE_STAGING,
        },
        Dxgi::Common::DXGI_SAMPLE_DESC,
    };

    use super::*;
    use crate::{DirectXDevices, directx_renderer::RENDER_TARGET_FORMAT};

    const WIDTH: usize = 64;
    const HEIGHT: usize = 48;

    fn erased_alphas(radius: f32) -> Result<Vec<u8>> {
        let devices = DirectXDevices::new()?;
        let (device, context) = (&devices.device, &devices.device_context);
        let globals = DirectXGlobalElements::new(device)?;
        let mut pipelines = DirectXRenderPipelines::new(device)?;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: WIDTH as u32,
            Height: HEIGHT as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: RENDER_TARGET_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let staging_desc = D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..desc
        };
        let (mut texture, mut staging, mut view) = (None, None, None);
        unsafe {
            device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            device.CreateTexture2D(&staging_desc, None, Some(&mut staging))?;
            device.CreateRenderTargetView(texture.as_ref().unwrap(), None, Some(&mut view))?;
            context.ClearRenderTargetView(view.as_ref().unwrap(), &[1.0; 4]);
        }
        erase_corners(
            &Target {
                device,
                context,
                view: &view,
                viewport: D3D11_VIEWPORT {
                    Width: WIDTH as f32,
                    Height: HEIGHT as f32,
                    MaxDepth: 1.0,
                    ..Default::default()
                },
            },
            &globals,
            &mut pipelines,
            radius,
        )?;
        let staging = staging.unwrap();
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let mut alphas = Vec::with_capacity(WIDTH * HEIGHT);
        unsafe {
            context.CopyResource(&staging, texture.as_ref().unwrap());
            context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for y in 0..HEIGHT {
                let row = (mapped.pData as *const u8).add(y * mapped.RowPitch as usize);
                let row = slice::from_raw_parts(row, WIDTH * 4);
                for pixel in row.as_chunks::<4>().0 {
                    assert_eq!([pixel[3]; 3], [pixel[0], pixel[1], pixel[2]]);
                    alphas.push(pixel[3]);
                }
            }
            context.Unmap(&staging, 0);
        }
        Ok(alphas)
    }

    fn covered(x: usize, y: usize, radius: f32) -> f32 {
        const STEPS: usize = 16;
        let inside = (0..STEPS * STEPS)
            .filter(|step| {
                let dx = radius - x as f32 - ((step % STEPS) as f32 + 0.5) / STEPS as f32;
                let dy = radius - y as f32 - ((step / STEPS) as f32 + 0.5) / STEPS as f32;
                dx <= 0.0 || dy <= 0.0 || dx.hypot(dy) <= radius
            })
            .count();
        inside as f32 / (STEPS * STEPS) as f32
    }

    #[test]
    fn the_corners_fade_out_along_a_true_arc() -> Result<()> {
        for radius in [16.0, 20.0, 24.0] {
            let alphas = erased_alphas(radius)?;
            let mut softened = 0;
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let (from_side, from_edge) = (x.min(WIDTH - 1 - x), y.min(HEIGHT - 1 - y));
                    let expected = covered(from_side, from_edge, radius);
                    let alpha = f32::from(alphas[y * WIDTH + x]) / 255.0;
                    assert!(
                        (alpha - expected).abs() < 0.13,
                        "{x},{y} at radius {radius}: {alpha} instead of {expected}"
                    );
                    softened += usize::from(alpha > 0.02 && alpha < 0.98);
                }
            }
            assert!(softened > 40, "only {softened} pixels are softened");
        }
        Ok(())
    }

    #[test]
    fn a_window_smaller_than_its_corners_is_left_alone() -> Result<()> {
        assert!(erased_alphas(40.0)?.iter().all(|alpha| *alpha == 255));
        Ok(())
    }
}
