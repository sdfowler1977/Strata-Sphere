package io.stratasphere.mobile;

import android.app.Activity;
import android.os.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.security.keystore.*;
import android.text.*;
import android.view.*;
import android.widget.*;
import android.util.Base64;
import java.security.KeyStore;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public final class Sphere extends Activity {
    static { System.loadLibrary("sphere"); }
    private static native byte[] render(byte[] data);
    static final int BG=0xff09161e, PANEL=0xff112630, EDGE=0xff233c48, MINT=0xff73e9ca, INK=0xfff2f7f8, DIM=0xffacc3cd, WARM=0xffffba7b;
    final Handler clock=new Handler(Looper.getMainLooper());
    final ExecutorService worker=Executors.newSingleThreadExecutor();
    final HashMap<String,String> drafts=new HashMap<>();
    final HashMap<String,EditText> edits=new HashMap<>();
    final ArrayList<Button> tabs=new ArrayList<>();
    LinearLayout root,content,bar;
    ScrollView scroll;
    TextView title,host;
    ProgressBar busy;
    JSONObject state=new JSONObject(), view=new JSONObject();
    String draft="",page="";
    boolean running=false,visible=false,closed=false,ready=false;
    int interval=0;
    final Runnable poll=()->submit(action("refresh"),true);
    int dp(int n){return Math.round(n*getResources().getDisplayMetrics().density);}
    LinearLayout layout(boolean vertical){
        LinearLayout l=new LinearLayout(this);
        l.setOrientation(vertical?LinearLayout.VERTICAL:LinearLayout.HORIZONTAL);
        l.setGravity(Gravity.CENTER_VERTICAL);return l;
    }
    GradientDrawable panel(int fill,int radius,int edge){
        GradientDrawable d=new GradientDrawable();d.setCornerRadius(dp(radius));d.setColor(fill);
        if(edge!=0)d.setStroke(dp(1),edge);return d;
    }
    TextView label(String value,int size,int color,boolean strong){
        TextView x=new TextView(this);x.setText(value);x.setTextSize(size);x.setTextColor(color);
        x.setTypeface(Typeface.create("sans-serif",strong?Typeface.BOLD:Typeface.NORMAL));
        x.setIncludeFontPadding(false);x.setLineSpacing(dp(2),1);return x;
    }
    Button button(String name,boolean primary,JSONObject event){
        Button b=new Button(this);b.setText(name);b.setAllCaps(false);b.setTextSize(14);b.setMinimumWidth(0);b.setMinWidth(0);
        b.setPadding(dp(15),dp(9),dp(15),dp(9));b.setMinHeight(dp(46));
        b.setBackground(panel(primary?MINT:EDGE,15,0));b.setTextColor(primary?BG:INK);
        b.setOnClickListener(v->submit(event,false));return b;
    }
    JSONObject action(String op){
        JSONObject a=new JSONObject();try{a.put("op",op);}catch(Exception ignored){}return a;
    }
    JSONObject dest(String name){
        JSONObject a=action("nav");try{a.put("page",name);}catch(Exception ignored){}return a;
    }
    LinearLayout.LayoutParams gap(int w,int h,int top){
        LinearLayout.LayoutParams p=new LinearLayout.LayoutParams(w,h);p.topMargin=dp(top);return p;
    }
    @Override public void onCreate(Bundle bundle){
        super.onCreate(bundle);
        root=layout(true);root.setGravity(Gravity.TOP);root.setBackgroundColor(BG);
        if(Build.VERSION.SDK_INT>=35)root.setOnApplyWindowInsetsListener((v,i)->{
            android.graphics.Insets z=i.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.ime()|WindowInsets.Type.displayCutout());
            v.setPadding(z.left,z.top,z.right,z.bottom);return WindowInsets.CONSUMED;});
        LinearLayout head=layout(false);head.setPadding(dp(18),dp(14),dp(15),dp(10));
        LinearLayout names=layout(true);
        TextView logo=label("STRATA-SPHERE",12,MINT,true);logo.setLetterSpacing(.15f);names.addView(logo);
        title=label("Computers",26,INK,true);names.addView(title,gap(-1,-2,6));
        host=label("Private link",14,DIM,false);host.setSingleLine();names.addView(host,gap(-1,-2,4));
        head.addView(names,new LinearLayout.LayoutParams(0,-2,1));
        head.addView(button("Refresh",false,action("refresh")));root.addView(head);
        busy=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);busy.setIndeterminate(true);
        busy.setIndeterminateTintList(android.content.res.ColorStateList.valueOf(MINT));root.addView(busy,-1,dp(3));
        scroll=new ScrollView(this);content=layout(true);content.setGravity(Gravity.TOP);
        content.setPadding(dp(16),0,dp(16),dp(24));scroll.addView(content,-1,-2);root.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        bar=layout(false);bar.setPadding(dp(5),dp(9),dp(5),dp(10));bar.setBackgroundColor(PANEL);
        String[] pages={"hosts","models","chats","monitor","tools"};
        String[] labels={"Hosts","Models","Chats","Live","Tools"};
        for(int i=0;i<pages.length;i++){
            Button b=button(labels[i],false,dest(pages[i]));b.setTextSize(13);b.setPadding(0,0,0,0);
            b.setTag(pages[i]);tabs.add(b);bar.addView(b,new LinearLayout.LayoutParams(0,dp(48),1));
        }
        root.addView(bar);setContentView(root);
        try{state=load();ready=true;submit(action("init"),false);}
        catch(Exception e){busy.setVisibility(View.INVISIBLE);content.addView(label("Android could not open your saved links. Unlock the phone and reopen Strata-Sphere.",16,WARM,false));}
    }
    SecretKey key()throws Exception{
        KeyStore store=KeyStore.getInstance("AndroidKeyStore");store.load(null);
        if(store.containsAlias("sphere"))return (SecretKey)store.getKey("sphere",null);
        KeyGenerator gen=KeyGenerator.getInstance("AES","AndroidKeyStore");
        gen.init(new KeyGenParameterSpec.Builder("sphere",KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT)
          .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build());
        return gen.generateKey();
    }
    JSONObject load()throws Exception{
        String data=getPreferences(0).getString("links","");
        if(data.isEmpty())return new JSONObject();
        String[] parts=data.split(":");
        Cipher c=Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.DECRYPT_MODE,key(),new GCMParameterSpec(128,Base64.decode(parts[0],2)));
        return new JSONObject(new String(c.doFinal(Base64.decode(parts[1],2)),StandardCharsets.UTF_8));
    }
    void save(String data)throws Exception{
        Cipher c=Cipher.getInstance("AES/GCM/NoPadding");c.init(Cipher.ENCRYPT_MODE,key());
        String result=Base64.encodeToString(c.getIV(),2)+":"+Base64.encodeToString(c.doFinal(data.getBytes(StandardCharsets.UTF_8)),2);
        if(!getPreferences(0).edit().putString("links",result).commit())throw new java.io.IOException();
    }
    void schedule(){clock.removeCallbacks(poll);if(visible&&interval>0&&!running)clock.postDelayed(poll,interval*1000L);}
    void submit(JSONObject event,boolean auto){
        if(!ready||closed)return;
        if(running){if(!auto)Toast.makeText(this,"Waiting for the computer…",Toast.LENGTH_SHORT).show();return;}
        clock.removeCallbacks(poll);running=true;if(!auto)busy.setVisibility(View.VISIBLE);
        JSONObject fields=new JSONObject();
        for(Map.Entry<String,EditText> e:edits.entrySet()){
            String x=e.getValue().getText().toString();
            try{fields.put(e.getKey(),x);}catch(Exception ignored){}
            drafts.put(draft+"/"+e.getKey(),x);
        }
        final JSONObject prev=state;
        worker.execute(()->{
            try{
                JSONObject req=new JSONObject().put("state",prev).put("action",event).put("inputs",fields);
                byte[] bytes=render(req.toString().getBytes(StandardCharsets.UTF_8));
                if(bytes==null)throw new java.io.IOException();
                JSONObject result=new JSONObject(new String(bytes,StandardCharsets.UTF_8));
                JSONObject next=result.getJSONObject("state"),v=result.getJSONObject("view");
                if(!prev.toString().equals(next.toString()))save(next.toString());
                runOnUiThread(()->{
                    if(closed)return;
                    running=false;busy.setVisibility(View.INVISIBLE);state=next;
                    for(Map.Entry<String,EditText> e:edits.entrySet()){
                        String x=e.getValue().getText().toString();
                        if(v.optBoolean("clear")&&(event.optString("op").equals("answer")?e.getKey().startsWith("q:"+event.optString("callId")+":"):!e.getKey().startsWith("q:"))&&x.equals(fields.optString(e.getKey()))){x="";e.getValue().setText("");}
                        drafts.put(draft+"/"+e.getKey(),x);
                    }
                    show(v,auto);
                });
            }catch(Exception e){runOnUiThread(()->{if(!closed){running=false;busy.setVisibility(View.INVISIBLE);
                Toast.makeText(this,"Could not update this view. Check the session before repeating an action.",Toast.LENGTH_LONG).show();}});}
        });
    }
    View make(JSONObject item){
        String key=item.optString("input");
        if(!key.isEmpty()){
            EditText x=edits.get(key);
            if(x==null){
                x=new EditText(this);x.setHintTextColor(DIM);x.setTextColor(INK);x.setTextSize(16);
                x.setBackground(panel(BG,15,EDGE));x.setPadding(dp(15),dp(13),dp(15),dp(13));x.setMinHeight(dp(52));x.setMaxLines(6);
                x.setInputType(key.equals("code")?InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD:InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE);
                x.setSaveEnabled(false);x.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
                x.setText(drafts.getOrDefault(draft+"/"+key,""));x.setSelection(x.length());edits.put(key,x);
            }
            x.setHint(item.optString("label"));return x;
        }
        if(item.has("heading")){
            TextView h=label(item.optString("heading"),17,MINT,true);h.setPadding(dp(3),dp(11),0,dp(1));return h;
        }
        if(item.has("samples")){
            JSONArray samples=item.optJSONArray("samples");
            View graph=new View(this){
                final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
                @Override protected void onDraw(Canvas canvas){
                    super.onDraw(canvas);
                    float left=dp(10), y=getHeight()-dp(9), width=getWidth()-2*left,h=getHeight()-dp(18);
                    double max=1;
                    for(int k=0;k<samples.length();k++)max=Math.max(max,samples.optDouble(k,0));
                    pen.setColor(EDGE);pen.setStrokeWidth(dp(1));
                    for(int k=0;k<3;k++)canvas.drawLine(left,y-k*h/2,left+width,y-k*h/2,pen);
                    pen.setColor(MINT);pen.setStrokeWidth(dp(2));pen.setStrokeCap(Paint.Cap.ROUND);
                    float px=0,py=0;
                    for(int k=0;k<samples.length();k++){
                        float x=left+k*width/(samples.length()-1);
                        float z=y-(float)(h*samples.optDouble(k,0)/max);
                        if(k>0)canvas.drawLine(px,py,x,z,pen);
                        px=x;py=z;
                    }
                }
                @Override protected void onMeasure(int w,int h){setMeasuredDimension(MeasureSpec.getSize(w),dp(84));}
            };
            graph.setBackground(panel(PANEL,15,0));graph.setContentDescription("Recent output tokens per second");return graph;
        }
        if(item.has("metric")){
            LinearLayout row=layout(false);row.setPadding(dp(16),dp(12),dp(16),dp(12));row.setBackground(panel(PANEL,15,0));
            row.addView(label(item.optString("metric"),14,DIM,false),new LinearLayout.LayoutParams(0,-2,1));
            row.addView(label(item.optString("value"),21,MINT,true));return row;
        }
        LinearLayout card=layout(true);String name=item.optString("title"),body=item.optString("body");
        boolean box=!(name.isEmpty()&&body.isEmpty());
        if(box){
            card.setPadding(dp(15),dp(14),dp(15),dp(14));card.setBackground(panel(PANEL,17,EDGE));
            if(!name.isEmpty())card.addView(label(name,16,name.contains("issue")?WARM:INK,true));
            if(!body.isEmpty()){TextView b=label(body,15,DIM,false);b.setTextIsSelectable(true);card.addView(b,gap(-1,-2,6));}
        }
        JSONArray buttons=item.optJSONArray("actions");
        if(buttons!=null&&buttons.length()>0){
            HorizontalScrollView sc=new HorizontalScrollView(this);LinearLayout actions=layout(false);
            for(int j=0;j<buttons.length();j++){
                JSONObject b=buttons.optJSONObject(j);LinearLayout.LayoutParams p=gap(-2,-2,0);p.rightMargin=dp(8);
                actions.addView(button(b.optString("label"),j==0,b.optJSONObject("action")),p);
            }
            sc.addView(actions);card.addView(sc,gap(-1,-2,box?12:0));
        }
        return card;
    }
    void show(JSONObject v,boolean auto){
        String next=v.optString("page"),scope=v.optString("draft");
        boolean change=!next.equals(page)||!scope.equals(draft);
        boolean bottom=content.getHeight()-scroll.getHeight()-scroll.getScrollY()<dp(96);
        if(change){content.removeAllViews();edits.clear();}
        view=v;draft=scope;page=next;interval=v.optInt("seconds");
        title.setText(v.optString("title"));host.setText(v.optString("host").isEmpty()?"Private link":v.optString("host"));
        for(Button b:tabs){
            boolean on=b.getTag().equals(v.optString("section"));b.setTextColor(on?BG:DIM);b.setBackground(panel(on?MINT:PANEL,15,0));
        }
        JSONArray rows=v.optJSONArray("cards");HashSet<String> used=new HashSet<>();
        for(int i=0;i<rows.length();i++){
            JSONObject row=rows.optJSONObject(i);
            if(row.has("input"))used.add(row.optString("input"));
            View old=content.getChildAt(i);
            String tag=row.toString();
            if(old!=null&&tag.equals(old.getTag()))continue;
            View x=make(row);x.setTag(tag);
            if(x==old)continue;
            if(x.getParent()!=null)content.removeView(x);
            if(i<content.getChildCount()&&!(content.getChildAt(i) instanceof EditText))content.removeViewAt(i);
            content.addView(x,i,gap(-1,-2,10));
        }
        while(content.getChildCount()>rows.length())content.removeViewAt(content.getChildCount()-1);
        edits.keySet().retainAll(used);
        if(page.equals("turn")&&(change||bottom||v.optBoolean("clear")))scroll.post(()->scroll.scrollTo(0,content.getHeight()));
        else if(change)scroll.scrollTo(0,0);
        schedule();
    }
    @Override public void onBackPressed(){
        if(page.equals("hosts"))super.onBackPressed();
        else submit(dest(page.equals("turn")||page.equals("history")||page.equals("tasks")?"chats":
            page.equals("expert")||page.equals("providers")?"models":page.equals("workspaces")?"settings":page.equals("settings")?"turn":"hosts"),false);
    }
    @Override protected void onResume(){super.onResume();visible=true;schedule();}
    @Override protected void onPause(){visible=false;clock.removeCallbacks(poll);super.onPause();}
    @Override protected void onDestroy(){closed=true;clock.removeCallbacks(poll);worker.shutdown();super.onDestroy();}
}
