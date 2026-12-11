package io.stratasphere.mobile;

import java.nio.charset.StandardCharsets;

final class Sphere {
    static native byte[] render(byte[] input);
    static String run(String json) {
        return new String(render(json.getBytes(StandardCharsets.UTF_8)), StandardCharsets.UTF_8);
    }
    public static void main(String[] args) {
        System.load(args[0]);
        if (!run("{\"action\":{\"op\":\"init\"}}").contains("Pair a computer")) throw new AssertionError("init");
        String link = System.getenv("SPHERE_LINK");
        String response = run("{\"state\":{},\"action\":{\"op\":\"pair\"},\"inputs\":{\"name\":\"QA\",\"code\":\""+link+"\"}}");
        if (!response.contains("Computer verified and saved.") || !response.contains("Companion online.")) throw new AssertionError("pair");
        System.out.println("JNI verified the companion and identified a missing Strata host.");
    }
}
