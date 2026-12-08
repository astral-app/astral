package app.astral.android;

import io.github.libxposed.api.XposedInterface;

final class NativeHooker implements XposedInterface.Hooker {
    private final long handle;

    NativeHooker(long handle) {
        this.handle = handle;
    }

    @Override
    public Object intercept(XposedInterface.Chain chain) throws Throwable {
        return Native.invokeNamed(handle, this, "intercept", new Object[] {chain});
    }

    @Override
    protected void finalize() {
        Native.releaseHandler(handle);
    }
}
