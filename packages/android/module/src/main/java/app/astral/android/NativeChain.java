package app.astral.android;

import java.lang.reflect.InvocationTargetException;
import java.util.Arrays;
import java.util.List;

public final class NativeChain {
    private final NativeHook hook;
    private final Object[] arguments;
    private boolean proceeded;
    private boolean originalFailed;
    private Object result;

    NativeChain(NativeHook hook, Object[] arguments) {
        this.hook = hook;
        this.arguments = arguments;
    }

    private int first() {
        return hook.instance ? 1 : 0;
    }

    public Object getThisObject() {
        return hook.instance ? arguments[0] : null;
    }

    public Object getArg(int index) {
        return arguments[first() + index];
    }

    public List<Object> getArgs() {
        return Arrays.asList(Arrays.copyOfRange(arguments, first(), arguments.length));
    }

    public Object proceed() throws Throwable {
        return invoke(arguments);
    }

    public Object proceed(Object[] replaced) throws Throwable {
        Object[] full = arguments.clone();
        System.arraycopy(replaced, 0, full, first(), Math.min(replaced.length, full.length - first()));
        return invoke(full);
    }

    private Object invoke(Object[] full) throws Throwable {
        try {
            Object receiver = hook.instance ? full[0] : null;
            result = hook.backup.invoke(receiver, Arrays.copyOfRange(full, first(), full.length));
            proceeded = true;
            return result;
        } catch (InvocationTargetException error) {
            originalFailed = true;
            throw error.getCause();
        }
    }

    boolean proceeded() {
        return proceeded;
    }

    boolean originalFailed() {
        return originalFailed;
    }

    Object result() {
        return result;
    }
}
