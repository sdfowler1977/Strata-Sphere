package io.stratasphere.mobile;

import java.nio.charset.StandardCharsets;

final class Sphere {
    static native byte[] render(byte[] input);
    static String run(String json) {
        return new String(render(json.getBytes(StandardCharsets.UTF_8)), StandardCharsets.UTF_8);
    }
    public static void main(String[] args) {
        System.load(args[0]);
        if (!run("{\"action\":{\"op\":\"init\"}}").contains("Conversation")) throw new AssertionError("init");
        String sha="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        String asset="{\"sphereRelease\":{\"draft\":false,\"prerelease\":false,\"tag_name\":\"stable\",\"assets\":[{\"name\":\"Strata-Sphere.apk\",\"browser_download_url\":\"https://github.com/sdfowler1977/Strata-Sphere/releases/download/stable/Strata-Sphere.apk\",\"digest\":\"sha256:"+sha+"\",\"size\":4096}]}}";
        if(!run(asset).contains(sha)||!run(asset.replace("/Strata-Sphere/","/RLLM/")).contains("error"))throw new AssertionError("wrong update source");
        String link = System.getenv("SPHERE_LINK");
        String response = run("{\"state\":{},\"action\":{\"op\":\"pair\"},\"inputs\":{\"name\":\"QA\",\"code\":\""+link+"\"}}");
        if (!response.contains("Computer verified and saved.") || !response.contains("Companion online.")) throw new AssertionError("pair");
        System.out.println("JNI verified the companion and identified a missing Strata host.");
    }
}
