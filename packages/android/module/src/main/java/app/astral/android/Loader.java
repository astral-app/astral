package app.astral.android;

import android.app.Activity;
import android.app.AppComponentFactory;
import android.app.Application;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.ContentProvider;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.util.Log;
import java.io.InputStream;
import java.util.Properties;

public final class Loader extends AppComponentFactory {
    private static final String PACKAGE = "com.discord";
    private static final String CONFIG = "assets/astral-loader.properties";

    private AppComponentFactory original = new AppComponentFactory();

    @Override
    public ClassLoader instantiateClassLoader(ClassLoader loader, ApplicationInfo info) {
        Properties config = config(loader);
        original = originalFactory(loader, config.getProperty("factory"));
        if (PACKAGE.equals(Application.getProcessName())) boot(loader, info, config.getProperty("signature", ""));
        return original.instantiateClassLoader(loader, info);
    }

    private static Properties config(ClassLoader loader) {
        Properties config = new Properties();
        try (InputStream input = loader.getResourceAsStream(CONFIG)) {
            if (input != null) config.load(input);
        } catch (Throwable error) {
            Log.e("astral", "Failed to read astral's loader config", error);
        }
        return config;
    }

    private static AppComponentFactory originalFactory(ClassLoader loader, String name) {
        if (name == null || name.isEmpty()) return new AppComponentFactory();
        try {
            return (AppComponentFactory) loader.loadClass(name).getDeclaredConstructor().newInstance();
        } catch (Throwable error) {
            Log.e("astral", "Failed to create Discord's component factory " + name, error);
            return new AppComponentFactory();
        }
    }

    private static void boot(ClassLoader loader, ApplicationInfo info, String signature) {
        try {
            System.loadLibrary("astral");
            Native.boot(loader, info, signature, NativeHandler.class);
        } catch (Throwable error) {
            Log.e("astral", "Failed to start astral", error);
        }
    }

    @Override
    public Application instantiateApplication(ClassLoader loader, String name)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return original.instantiateApplication(loader, name);
    }

    @Override
    public Activity instantiateActivity(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return original.instantiateActivity(loader, name, intent);
    }

    @Override
    public BroadcastReceiver instantiateReceiver(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return original.instantiateReceiver(loader, name, intent);
    }

    @Override
    public Service instantiateService(ClassLoader loader, String name, Intent intent)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return original.instantiateService(loader, name, intent);
    }

    @Override
    public ContentProvider instantiateProvider(ClassLoader loader, String name)
            throws InstantiationException, IllegalAccessException, ClassNotFoundException {
        return original.instantiateProvider(loader, name);
    }
}
