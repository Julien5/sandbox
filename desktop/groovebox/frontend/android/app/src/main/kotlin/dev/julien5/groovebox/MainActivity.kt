package dev.julien5.groovebox.debug

import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    companion object {
        init {
            System.loadLibrary("rust_lib_groovebox")
        }
    }
}
