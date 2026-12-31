import io.github.headlesshq.headlessmc.lwjgl.api.RedirectionApi;
import java.lang.instrument.Instrumentation;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/** What HeadlessMc 3.0.0-RC9 doesn't know yet of the game since 26.4: that there is something to draw with, and memory of it */
public final class Graphics {
    private static final int MAX_TEXTURE_SIZE = 3379;
    private static final int MAX_TEXTURE_BUFFER_SIZE = 35883;
    private static final int UNIFORM_BUFFER_OFFSET_ALIGNMENT = 35380;

    public static void premain(final String options, final Instrumentation game) {
        final var instead = RedirectionApi.getRedirectionManager();
        instead.redirect("Lorg/lwjgl/sdl/SDLVideo;SDL_GL_LoadLibrary(Ljava/nio/ByteBuffer;)Z", (self, name, type, args) -> true);
        instead.redirect("Lorg/lwjgl/opengl/GL30C;glMapBufferRange(IJJI)Ljava/nio/ByteBuffer;",
            (self, name, type, args) -> ByteBuffer.allocateDirect(Math.toIntExact((long) args[2])).order(ByteOrder.nativeOrder()));
        instead.redirect("Lorg/lwjgl/opengl/GL11C;glGetInteger(I)I", (self, name, type, args) -> switch ((int) args[0]) {
            case MAX_TEXTURE_SIZE -> 16384;
            case MAX_TEXTURE_BUFFER_SIZE -> 1 << 27;
            case UNIFORM_BUFFER_OFFSET_ALIGNMENT -> 256;
            default -> 0;
        });
    }
}
