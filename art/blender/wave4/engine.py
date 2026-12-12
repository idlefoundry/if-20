import bpy

def configure(samples):
    sc = bpy.context.scene
    cp = bpy.context.preferences.addons['cycles'].preferences
    for backend in ('OPTIX',):
        try:
            cp.compute_device_type = backend
            cp.get_devices()
            for d in cp.devices:
                d.use = d.type == backend and 'NVIDIA L4' in d.name
            if sum((bool(d.use) for d in cp.devices)) == 1:
                break
        except Exception:
            continue
    else:
        raise RuntimeError('No L4 GPU found')
    assert all((d.type == backend for d in cp.devices if d.use))
    sc.render.engine = 'CYCLES'
    c = sc.cycles
    c.device = 'GPU'
    c.samples = samples
    c.use_adaptive_sampling = False
    c.use_denoising = True
    c.denoiser = 'OPENIMAGEDENOISE'
    if hasattr(c, 'denoising_use_gpu'):
        c.denoising_use_gpu = True
    print('OIDN GPU option', getattr(c, 'denoising_use_gpu', None), flush=True)
    c.max_bounces = 6
    c.glossy_bounces = 3
    c.transmission_bounces = 6
    c.diffuse_bounces = 2
    c.sample_clamp_indirect = 5
    c.blur_glossy = 0.5
    sc.view_settings.view_transform = 'AgX'
    sc.view_settings.look = 'AgX - Medium High Contrast'
    sc.render.resolution_percentage = 100
    sc.render.image_settings.file_format = 'PNG'
    sc.render.image_settings.color_mode = 'RGB'
    sc.render.image_settings.compression = 12
    sc.render.use_persistent_data = True
    print('DEVICES', [(d.name, d.type, d.use) for d in cp.devices], flush=True)
    return (sc, backend)
