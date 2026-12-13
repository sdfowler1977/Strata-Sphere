package io.stratasphere.mobile;

import android.app.Activity;
import android.content.*;
import android.content.pm.*;
import android.net.Uri;
import android.os.*;
import android.widget.Toast;
import java.io.*;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.concurrent.Executors;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

public final class Updates extends ContentProvider {
    private static final String FEED="https://api.github.com/repos/sdfowler1977/Strata-Sphere/releases/latest";
    private static final Uri URI=Uri.parse("content://io.stratasphere.mobile.update/Strata-Sphere.apk");
    private static final java.util.concurrent.ExecutorService queue=Executors.newSingleThreadExecutor();
    private static SharedPreferences prefs(Context a){return a.getSharedPreferences("release-updates",0);}
    private static File apk(Context a){return new File(a.getNoBackupFilesDir(),"Strata-Sphere.apk");}
    public static boolean enabled(Context a){return prefs(a).getBoolean("sphereAutomatic",false);}
    public static void toggle(Activity a,boolean on){
        prefs(a).edit().putBoolean("sphereAutomatic",on).apply();
        if(on)check(a,false,false);
    }
    static void resume(Activity a){
        if(prefs(a).getBoolean("sourcePending",false)){
            prefs(a).edit().remove("sourcePending").apply();
            if(a.getPackageManager().canRequestPackageInstalls())a.getWindow().getDecorView().postDelayed(()->check(a,true,true),500);
        }
    }
    static void open(Activity a){if(enabled(a))check(a,true,false);}
    static void settings(Activity a){
        new android.app.AlertDialog.Builder(a).setTitle("Strata-Sphere updates")
            .setMessage("Automatic updates · "+(enabled(a)?"On":"Off")+"\n\n"+prefs(a).getString("status","Check on launch and download in the background. Android opens the installer on the next launch."))
            .setPositiveButton("Check now",(d,i)->check(a,true,true))
            .setNeutralButton(enabled(a)?"Turn off":"Turn on",(d,i)->toggle(a,!enabled(a)))
            .setNegativeButton("Close",null).show();
    }
    private static JSONObject invoke(String op,JSONObject value)throws Exception{
        byte[] bytes=Sphere.render(new JSONObject().put(op,value).toString().getBytes(StandardCharsets.UTF_8));
        if(bytes==null)throw new IOException("Could not read the release");
        JSONObject result=new JSONObject(new String(bytes,StandardCharsets.UTF_8));
        if(result.has("error"))throw new IOException(result.getString("error"));
        return result;
    }
    private static void download(String url,OutputStream out,long limit)throws Exception{
        HttpsURLConnection c=(HttpsURLConnection)new URL(url).openConnection();
        c.setRequestProperty("User-Agent","Strata-Sphere-Android");c.setConnectTimeout(12000);c.setReadTimeout(30000);
        c.setUseCaches(false);
        try{
            if(c.getResponseCode()!=200||!"https".equals(c.getURL().getProtocol()))throw new IOException("GitHub returned "+c.getResponseCode());
            try(InputStream in=c.getInputStream()){
                byte[] buf=new byte[65536];long n=0;
                for(int k;(k=in.read(buf))!=-1;){n+=k;if(n>limit)throw new IOException("Unexpected download size");out.write(buf,0,k);}
            }
        }finally{c.disconnect();}
    }
    private static String hex(byte[] bytes){
        StringBuilder b=new StringBuilder();
        for(byte v:bytes)b.append(String.format(java.util.Locale.ROOT,"%02x",v&255));
        return b.toString();
    }
    private static String signer(PackageInfo info)throws Exception{
        Signature[] sigs=Build.VERSION.SDK_INT>=28?info.signingInfo.getApkContentsSigners():info.signatures;
        if(sigs==null||sigs.length!=1)throw new IOException("Unexpected signing identity");
        return hex(MessageDigest.getInstance("SHA-256").digest(sigs[0].toByteArray()));
    }
    private static long version(PackageInfo info){return Build.VERSION.SDK_INT>=28?info.getLongVersionCode():info.versionCode;}
    private static boolean verify(Context a,File file,String sha)throws Exception{
        MessageDigest hash=MessageDigest.getInstance("SHA-256");
        try(FileInputStream in=new FileInputStream(file)){
            byte[] buf=new byte[65536];for(int n;(n=in.read(buf))!=-1;)hash.update(buf,0,n);
        }
        if(!sha.equals(hex(hash.digest())))throw new IOException("APK checksum mismatch");
        PackageManager pm=a.getPackageManager();
        int flags=Build.VERSION.SDK_INT>=28?PackageManager.GET_SIGNING_CERTIFICATES:PackageManager.GET_SIGNATURES;
        PackageInfo current=pm.getPackageInfo(a.getPackageName(),flags),candidate=pm.getPackageArchiveInfo(file.getPath(),flags);
        if(candidate==null)throw new IOException("Unreadable Android update");
        return invoke("validateSphere",new JSONObject().put("package",candidate.packageName)
            .put("installedSigner",signer(current)).put("apkSigner",signer(candidate))
            .put("installed",version(current)).put("proposed",version(candidate))).getBoolean("newer");
    }
    private static void status(Activity a,String text,boolean notify){
        prefs(a).edit().putString("status",text).apply();
        if(notify)a.runOnUiThread(()->Toast.makeText(a,text,Toast.LENGTH_LONG).show());
    }
    private static void offer(Activity a,boolean manual){
        a.runOnUiThread(()->{
            if(a.isFinishing()||a.isDestroyed()||(!manual&&!enabled(a)))return;
            if(!a.hasWindowFocus()){status(a,"Update ready. Choose Check now to install.",manual);return;}
            try{
                if(!a.getPackageManager().canRequestPackageInstalls()){
                    status(a,"Allow updates from Strata-Sphere, then choose Check now.",true);
                    prefs(a).edit().putBoolean("sourcePending",true).apply();
                    a.startActivity(new Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+a.getPackageName())));
                }else{
                    a.startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(URI,"application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
                }
            }catch(RuntimeException e){status(a,"Android could not open the installer.",true);}
        });
    }
    private static void check(Activity a,boolean opening,boolean manual){
        if(manual)status(a,"Checking Strata-Sphere…",true);
        queue.execute(()->{
            File dest=apk(a),temp=new File(a.getNoBackupFilesDir(),"download-sphere.apk");
            SharedPreferences p=prefs(a);
            try{
                if(dest.isFile()){
                    boolean newer;
                    try{newer=verify(a,dest,p.getString("ready",""));}catch(Exception bad){dest.delete();throw bad;}
                    if(newer){if(opening)offer(a,manual);return;}
                    dest.delete();
                }
                ByteArrayOutputStream data=new ByteArrayOutputStream();
                download(FEED,data,950000);
                JSONObject asset=invoke("sphereRelease",new JSONObject(data.toString("UTF-8")));
                String sha=asset.getString("sha");
                if(!manual&&sha.equals(p.getString("current","")))return;
                if(!manual&&!enabled(a))return;
                try(FileOutputStream out=new FileOutputStream(temp)){download(asset.getString("url"),out,asset.getLong("size"));out.getFD().sync();}
                if(temp.length()!=asset.getLong("size"))throw new IOException("Incomplete APK");
                if(!verify(a,temp,sha)){
                    p.edit().putString("current",sha).apply();status(a,"Strata-Sphere is up to date.",manual);return;
                }
                if(!manual&&!enabled(a))return;
                if(!p.edit().putString("ready",sha).commit()||!temp.renameTo(dest))throw new IOException("Could not stage update");
                status(a,"Update ready for the next launch.",false);
                if(manual)offer(a,true);
            }catch(Exception e){status(a,"Update check failed · "+e.getMessage(),manual);}
            finally{temp.delete();}
        });
    }
    @Override public boolean onCreate(){return true;}
    @Override public String getType(Uri uri){return URI.equals(uri)?"application/vnd.android.package-archive":null;}
    @Override public ParcelFileDescriptor openFile(Uri uri,String mode)throws FileNotFoundException{
        if(!URI.equals(uri)||!"r".equals(mode))throw new FileNotFoundException();
        return ParcelFileDescriptor.open(apk(getContext()),ParcelFileDescriptor.MODE_READ_ONLY);
    }
    @Override public android.database.Cursor query(Uri uri,String[] p,String s,String[] a,String order){
        if(!URI.equals(uri))return null;
        android.database.MatrixCursor c=new android.database.MatrixCursor(new String[]{"_display_name","_size"});
        c.addRow(new Object[]{"Strata-Sphere.apk",apk(getContext()).length()});return c;
    }
    @Override public Uri insert(Uri uri,ContentValues values){throw new UnsupportedOperationException();}
    @Override public int update(Uri uri,ContentValues values,String s,String[] a){throw new UnsupportedOperationException();}
    @Override public int delete(Uri uri,String s,String[] a){throw new UnsupportedOperationException();}
}
