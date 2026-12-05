//! Renderer selection and hardware probing independent of application state.

use crate::app;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SelectedRenderer {
    Wgpu,
    Software,
    Glow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AdapterProbe {
    HardwareWgpu,
    SoftwareWgpu,
    Unavailable,
}

pub(crate) fn select_renderer(
    use_software: bool,
    use_wgpu: bool,
    use_glow: bool,
    probe: impl FnOnce() -> AdapterProbe,
) -> SelectedRenderer {
    if use_software {
        SelectedRenderer::Software
    } else if use_wgpu {
        SelectedRenderer::Wgpu
    } else if use_glow {
        SelectedRenderer::Glow
    } else {
        match probe() {
            AdapterProbe::HardwareWgpu => SelectedRenderer::Wgpu,
            AdapterProbe::SoftwareWgpu | AdapterProbe::Unavailable => SelectedRenderer::Software,
        }
    }
}

pub(crate) fn probe_wgpu_adapter(config: &eframe::egui_wgpu::WgpuConfiguration) -> AdapterProbe {
    let eframe::egui_wgpu::WgpuSetup::CreateNew(ref setup) = config.wgpu_setup else {
        return AdapterProbe::HardwareWgpu;
    };
    let instance =
        eframe::egui_wgpu::wgpu::Instance::new(eframe::egui_wgpu::wgpu::InstanceDescriptor {
            backends: setup.instance_descriptor.backends,
            flags: setup.instance_descriptor.flags,
            memory_budget_thresholds: setup.instance_descriptor.memory_budget_thresholds,
            backend_options: setup.instance_descriptor.backend_options.clone(),
            display: None,
        });
    match pollster::block_on(instance.request_adapter(
        &eframe::egui_wgpu::wgpu::RequestAdapterOptions {
            power_preference: setup.power_preference,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        },
    )) {
        Ok(adapter) => {
            let info = adapter.get_info();
            if info.device_type == eframe::egui_wgpu::wgpu::DeviceType::Cpu
                || app::is_software_adapter_name(&info.name)
            {
                AdapterProbe::SoftwareWgpu
            } else {
                AdapterProbe::HardwareWgpu
            }
        }
        Err(_) => AdapterProbe::Unavailable,
    }
}
