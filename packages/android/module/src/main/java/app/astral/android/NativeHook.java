package app.astral.android;

import android.util.Log;
import java.lang.reflect.Executable;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public final class NativeHook {
    private final long handle;
    private final boolean passthrough;
    final boolean instance;
    Method backup;

    NativeHook(long handle, Executable target, boolean passthrough) {
        this.handle = handle;
        this.passthrough = passthrough;
        this.instance = !Modifier.isStatic(target.getModifiers());
    }

    static Method callbackMethod() throws NoSuchMethodException {
        return NativeHook.class.getDeclaredMethod("callback", Object[].class);
    }

    public Object callback(Object[] arguments) throws Throwable {
        NativeChain chain = new NativeChain(this, arguments);
        try {
            return Native.invokeNamed(handle, this, "intercept", new Object[] {chain});
        } catch (Throwable error) {
            if (passthrough || chain.originalFailed()) throw error;
            Log.e("astral", "A hook failed; running the original method", error);
            return chain.proceeded() ? chain.result() : chain.proceed();
        }
    }

    @Override
    protected void finalize() {
        Native.releaseHandler(handle);
    }
}
