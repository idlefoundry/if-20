import bpy

def configure(samples):
    sc = bpy.context.scene
    cp = bpy.context.preferences.addons['cycles'].preferences
    import os
    backend = os.environ.get('IF20_CYCLES_BACKEND', 'OPTIX')
    assert backend in ('METAL', 'OPTIX', 'HIP')
    cp.compute_device_type = backend
    cp.get_devices()
    gpu = next((d for d in cp.devices if d.type == backend), None)
    if gpu is None:
        raise RuntimeError(f'Cycles device {backend} unavailable')
    for d in cp.devices:
        d.use = d.id == gpu.id
    assert sum(bool(d.use) for d in cp.devices) == 1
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
