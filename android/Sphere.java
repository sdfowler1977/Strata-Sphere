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
    static native byte[] render(byte[] data);
    boolean dark;
    int BG,PANEL,EDGE,MINT,INK,DIM,WARM,GLASS,ON;
    LinearLayout surface,footer,composer;
    EditText message;
    ImageButton send;
    TextView heading,status;
    Button model,agent,mode,rate;
    JSONObject waiting;
    boolean automatic;
    boolean connected(){return !view.optString("host").isEmpty();}
    boolean chat(){return "turn".equals(page);}
    boolean live(){return view.optBoolean("live");}
    void theme(){
        dark=(getResources().getConfiguration().uiMode&android.content.res.Configuration.UI_MODE_NIGHT_MASK)==android.content.res.Configuration.UI_MODE_NIGHT_YES;
        BG=dark?0xff0e1113:0xfff9fafb;
        PANEL=dark?0xff161a1d:0xffffffff;
        EDGE=dark?0xff2a3036:0xffdee5ee;
        INK=dark?0xffeef1f3:0xff221e1f;
        DIM=dark?0xffa9b3bb:0xff646970;
        MINT=dark?0xff34d399:0xff0c8a60;
        WARM=dark?0xfff8c96a:0xff8a5a00;
        GLASS=dark?0xdb161a1d:0xdfffffff;
        ON=dark?0xff052e20:0xffffffff;
        getWindow().setStatusBarColor(BG);getWindow().setNavigationBarColor(BG);
        if(Build.VERSION.SDK_INT>=30){
            android.view.WindowInsetsController c=getWindow().getDecorView().getWindowInsetsController();
            int flags=android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS|android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            if(c!=null)c.setSystemBarsAppearance(dark?0:flags,flags);else getWindow().getDecorView().post(()->{android.view.WindowInsetsController attached=getWindow().getDecorView().getWindowInsetsController();if(attached!=null)attached.setSystemBarsAppearance(dark?0:flags,flags);});
        }else if(!dark)getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    }
    final Handler clock=new Handler(Looper.getMainLooper());
    final ExecutorService worker=Executors.newSingleThreadExecutor();
    final HashMap<String,String> drafts=new HashMap<>();
    final HashMap<String,EditText> edits=new HashMap<>();

    LinearLayout root,content;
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
        b.setBackground(panel(PANEL,10,EDGE));b.setTextColor(MINT);
        b.setOnClickListener(v->{
            if("updates".equals(event.optString("op"))){Updates.settings(this);return;}
            if("webSettings".equals(event.optString("op"))){go("localWeb");return;}
            if("sharedProfile".equals(event.optString("op"))){
                Intent local=new Intent();local.setClassName(this,"com.local.client.Activity");
                local.putExtra("sphere.page","shared");local.putExtra("sphere.url",event.optString("url"));startActivity(local);
            }else submit(event,false);
        });return b;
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
    Button plain(String text,Runnable action){
        Button b=new Button(this);b.setText(text);b.setTextSize(12);b.setAllCaps(false);b.setTextColor(MINT);b.setMinHeight(dp(48));b.setMinWidth(0);b.setMinimumWidth(0);b.setPadding(dp(8),0,dp(8),0);
        b.setBackground(new android.graphics.drawable.RippleDrawable(android.content.res.ColorStateList.valueOf((MINT&0xffffff)|0x33000000),panel(PANEL,10,EDGE),null));
        b.setOnClickListener(v->action.run());return b;
    }
    int drawable(String name){return getResources().getIdentifier(name,"drawable",getPackageName());}
    ImageButton icon(String resource,String description,Runnable action){
        ImageButton button=new ImageButton(this);button.setContentDescription(description);button.setTooltipText(description);
        button.setImageResource(drawable(resource));button.setImageTintList(android.content.res.ColorStateList.valueOf(MINT));
        button.setBackground(panel(Color.TRANSPARENT,24,0));button.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        button.setPadding(dp(12),dp(12),dp(12),dp(12));button.setMinimumWidth(dp(48));button.setMinimumHeight(dp(48));
        button.setOnClickListener(v->action.run());return button;
    }
    void go(String where){
        if(where.equals("updates")){Updates.settings(this);return;}
        if(where.equals("phone")||where.equals("localWeb")||where.equals("localModels")||where.equals("localNew")){
            Intent local=new Intent();local.setClassName(this,"com.local.client.Activity");
            local.putExtra("sphere.page",where.equals("localWeb")?"web":where.equals("localModels")?"models":where.equals("localNew")?"new":"chat");
            startActivity(local);return;
        }
        if(where.startsWith("!")){submit(action(where.substring(1)),false);return;}
        submit(dest(connected()||where.equals("turn")||where.equals("app")?where:"hosts"),false);
    }
    void menu(String name,String... pairs){
        android.app.AlertDialog.Builder d=new android.app.AlertDialog.Builder(this,dark?android.app.AlertDialog.THEME_DEVICE_DEFAULT_DARK:android.app.AlertDialog.THEME_DEVICE_DEFAULT_LIGHT);
        ScrollView scroll=new ScrollView(this);LinearLayout options=layout(true);scroll.addView(options,-1,-2);
        options.setPadding(dp(16),dp(8),dp(16),dp(8));options.setBackgroundColor(BG);
        d.setTitle(name).setView(scroll).setNegativeButton("Close",null);
        android.app.AlertDialog dialog=d.create();
        for(int i=0;i<pairs.length;i+=2){final String page=pairs[i+1];Button b=plain(pairs[i],()->{dialog.dismiss();go(page);});
            options.addView(b,gap(-1,-2,8));}
        dialog.show();
    }
    void navigation(){
        menu("Strata-Sphere","Chat","turn","History","chats","Workspace","workspaces","Remote","hosts","App settings","app","Updates","updates","Web & browser","localWeb","Agent settings","agent","Strata models","models","GPUs & loading","hardware","Analytics","monitor","Phone & API chat","phone");
    }
    void chooseModel(){
        menu("Choose LLM","Strata models","models","Download models","catalog","Model sharing","network","Strata APIs","providers","Add API to Strata","provider","AI Core & phone models","localModels","Add API on this phone","localNew");
    }
    void extras(){
        if(live())menu("Conversation actions","Send instructions","!steer","Queue message","!queue","Stop task","!stop","Chat settings","settings","Tools & MCP","tools");
        else menu("Conversation actions","New chat","!new","Workspace","workspaces","Chat settings","settings","Tools & MCP","tools","Scheduled tasks","tasks","Phone & API chat","phone");
    }
    Button foot(String text,String description,Runnable cb){
        Button b=plain(text,cb);b.setContentDescription(description);b.setBackgroundColor(Color.TRANSPARENT);b.setSingleLine(true);b.setEllipsize(TextUtils.TruncateAt.END);
        footer.addView(b,new LinearLayout.LayoutParams(0,-1,1));return b;
    }
    @Override public void onCreate(Bundle bundle){
        super.onCreate(bundle);theme();if(bundle==null)getWindow().getDecorView().postDelayed(()->Updates.open(this),1000);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE|WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN);
        FrameLayout scene=new FrameLayout(this);scene.setBackgroundColor(BG);
        ImageView wallpaper=new ImageView(this);wallpaper.setScaleType(ImageView.ScaleType.CENTER_CROP);
        wallpaper.setImageResource(drawable(dark?"wallpaper_dark":"wallpaper_light"));scene.addView(wallpaper,-1,-1);
        root=layout(true);root.setGravity(Gravity.TOP);root.setPadding(dp(8),0,dp(8),dp(8));root.setFocusableInTouchMode(true);
        if(Build.VERSION.SDK_INT>=35)root.setOnApplyWindowInsetsListener((v,i)->{
            android.graphics.Insets z=i.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.ime()|WindowInsets.Type.displayCutout());
            v.setPadding(dp(8)+z.left,z.top,dp(8)+z.right,dp(8)+z.bottom);return WindowInsets.CONSUMED;});
        LinearLayout head=layout(false);head.setBackground(panel(GLASS,12,EDGE));
        head.addView(icon("actions","Navigation",this::navigation),dp(48),dp(48));
        LinearLayout names=layout(true);names.setGravity(Gravity.CENTER_VERTICAL);names.setPadding(dp(4),0,dp(4),0);
        title=label("Strata-Sphere",16,INK,true);title.setSingleLine();title.setEllipsize(TextUtils.TruncateAt.END);names.addView(title);
        host=label("",10,DIM,false);host.setSingleLine();host.setEllipsize(TextUtils.TruncateAt.END);names.addView(host);
        names.setOnClickListener(v->{if(chat())chooseModel();else go("!refresh");});
        head.addView(names,new LinearLayout.LayoutParams(0,-1,1));
        head.addView(icon("history","Chat history",()->go("chats")),dp(48),dp(48));
        head.addView(icon("message","Edit connection",()->go("hosts")),dp(48),dp(48));
        root.addView(head,gap(-1,dp(48),6));
        busy=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);busy.setIndeterminate(true);busy.setIndeterminateTintList(android.content.res.ColorStateList.valueOf(MINT));
        root.addView(busy,gap(-1,dp(3),2));surface=layout(true);surface.setGravity(Gravity.TOP);
        LinearLayout.LayoutParams main=new LinearLayout.LayoutParams(-1,0,1);main.topMargin=dp(3);root.addView(surface,main);
        heading=label("CONVERSATION",12,INK,false);heading.setLetterSpacing(.12f);heading.setGravity(Gravity.CENTER_VERTICAL);
        heading.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));heading.setPadding(dp(16),dp(4),dp(16),0);
        surface.addView(heading,-1,dp(36));
        scroll=new ScrollView(this);scroll.setFillViewport(true);content=layout(true);content.setGravity(Gravity.TOP);
        scroll.addView(content,-1,-2);surface.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        status=label("",11,DIM,false);status.setMaxLines(2);status.setPadding(dp(12),dp(4),dp(12),dp(4));status.setOnClickListener(v->go("monitor"));surface.addView(status,-1,-2);
        footer=layout(false);footer.setPadding(dp(12),0,dp(12),0);
        model=foot("Choose LLM ▾","Change chat model",this::chooseModel);model.setGravity(Gravity.START|Gravity.CENTER_VERTICAL);
        agent=foot("Agent ▾","Agent settings",()->go("settings"));
        mode=foot("Manual ▾","Strata mode",()->go("modes"));
        rate=foot("— tok/s","Analytics",()->go("monitor"));rate.setSingleLine(false);rate.setMaxLines(2);rate.setGravity(Gravity.END|Gravity.CENTER_VERTICAL);rate.setTextColor(DIM);
        surface.addView(footer,-1,dp(56));
        composer=layout(false);composer.setGravity(Gravity.BOTTOM);composer.setPadding(dp(4),dp(4),dp(4),dp(4));composer.setBackground(panel(PANEL,12,EDGE));
        composer.addView(icon("addition","Conversation actions",this::extras),dp(48),dp(48));
        message=new EditText(this);message.setTextColor(INK);message.setHintTextColor(DIM);message.setTextSize(16);message.setHint("Ask anything");
        message.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE|InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        message.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_FULLSCREEN);message.setMinLines(1);message.setMaxLines(3);message.setMinHeight(dp(48));message.setBackgroundColor(Color.TRANSPARENT);message.setPadding(dp(8),dp(10),dp(8),dp(10));message.setSaveEnabled(false);
        composer.addView(message,new LinearLayout.LayoutParams(0,-2,1));
        send=icon("arrow_up","Send",()->{if(!connected())go("hosts");else if(live()&&message.length()==0)go("!stop");else go(live()?"!steer":"!send");});
        send.setBackground(panel(MINT,10,0));send.setImageTintList(android.content.res.ColorStateList.valueOf(ON));
        message.addTextChangedListener(new TextWatcher(){public void beforeTextChanged(CharSequence s,int start,int count,int after){}public void onTextChanged(CharSequence s,int start,int before,int count){updateSend();}public void afterTextChanged(Editable e){}});
        composer.addView(send,dp(48),dp(48));LinearLayout.LayoutParams cp=gap(-1,-2,0);cp.setMargins(dp(8),0,dp(8),dp(8));surface.addView(composer,cp);
        scene.addView(root,-1,-1);setContentView(scene);root.requestFocus();
        try{state=load();ready=true;submit(action("init"),false);}
        catch(Exception e){busy.setVisibility(View.INVISIBLE);content.addView(label("Android could not open saved links. Unlock the phone and retry.",16,WARM,false));}
    }
    void updateSend(){
        if(send==null)return;
        boolean cancel=live()&&message.length()==0;
        send.setImageResource(drawable(cancel?"cancellation":"arrow_up"));
        send.setContentDescription(cancel?"Stop":live()?"Send instructions":"Send");
        send.setEnabled(!connected()||view.optBoolean("canSend"));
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
        if(running){if(!auto&&automatic)waiting=event;else if(!auto)Toast.makeText(this,"Waiting for the computer…",Toast.LENGTH_SHORT).show();return;}automatic=auto;
        if("pickFolder".equals(event.optString("op"))&&!event.optString("purpose").endsWith("Path"))Toast.makeText(this,"Choose a folder on the Strata computer.",Toast.LENGTH_LONG).show();
        clock.removeCallbacks(poll);running=true;if(!auto)busy.setVisibility(View.VISIBLE);
        JSONObject fields=new JSONObject();
        for(Map.Entry<String,EditText> e:edits.entrySet()){
            String x=e.getValue().getText().toString();
            try{fields.put(e.getKey(),x);}catch(Exception ignored){}
            if(!e.getKey().equals("code")&&!e.getKey().equals("apiKey"))drafts.put(draft+"/"+e.getKey(),x);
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
                        if(!e.getKey().equals("code")&&!e.getKey().equals("apiKey"))drafts.put(draft+"/"+e.getKey(),x);
                    }
                    show(v,auto);
                    if(waiting!=null){JSONObject command=waiting;waiting=null;submit(command,false);}
                });
            }catch(Exception e){runOnUiThread(()->{if(!closed){running=false;waiting=null;busy.setVisibility(View.INVISIBLE);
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
                x.setInputType((key.equals("code")||key.equals("apiKey"))?InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD:InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_FLAG_MULTI_LINE);
                x.setSaveEnabled(false);x.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
                x.setText(drafts.getOrDefault(draft+"/"+key,""));x.setSelection(x.length());edits.put(key,x);
            }
            x.setHint(item.optString("label"));return x;
        }
        if(item.has("heading")){
            TextView h=label(item.optString("heading"),17,MINT,true);h.setPadding(dp(3),dp(11),0,dp(1));return h;
        }
        if(item.optBoolean("welcome")){
            LinearLayout intro=layout(true);intro.setGravity(Gravity.CENTER);intro.setPadding(dp(16),dp(20),dp(16),dp(20));
            TextView brand=label("Start a conversation",22,INK,true);brand.setGravity(Gravity.CENTER);intro.addView(brand);
            TextView help=label(connected()?view.optString("host")+" · "+view.optString("model"):"Connect a Strata computer or choose a model on this phone.",15,DIM,false);
            help.setGravity(Gravity.CENTER);intro.addView(help,gap(-1,-2,6));
            if(!connected()){
                intro.addView(plain("Connect to Strata",()->go("hosts")),gap(-1,-2,12));
                intro.addView(plain("AI Core & other APIs",this::chooseModel),gap(-1,-2,8));
            }
            return intro;
        }
        if(item.optString("messageRole").length()>0){
            LinearLayout line=layout(true);line.setPadding(dp(6),dp(6),dp(6),dp(4));
            line.addView(label(item.optString("title"),12,MINT,true));
            TextView prose=label(item.optString("body"),16,INK,false);prose.setTextIsSelectable(true);line.addView(prose,gap(-1,-2,3));return line;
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
            LinearLayout actions=null;
            int remaining=0,available=Math.max(dp(120),(scroll.getWidth()>0?scroll.getWidth():getResources().getDisplayMetrics().widthPixels)-dp(box?88:58));
            for(int j=0;j<buttons.length();j++){
                JSONObject b=buttons.optJSONObject(j);
                Button action=button(b.optString("label"),j==0,b.optJSONObject("action"));
                action.measure(View.MeasureSpec.makeMeasureSpec(available,View.MeasureSpec.AT_MOST),View.MeasureSpec.UNSPECIFIED);
                int needed=action.getMeasuredWidth()+dp(8);
                if(actions==null || remaining<needed){
                    actions=layout(false);card.addView(actions,gap(-1,-2,j==0?(box?12:0):6));remaining=available;
                }
                LinearLayout.LayoutParams p=gap(-2,-2,0);p.rightMargin=dp(8);actions.addView(action,p);remaining-=needed;
            }
        }
        return card;
    }
    String pretty(String v,String fallback){return v.isEmpty()?fallback:v.substring(0,1).toUpperCase(Locale.ROOT)+v.substring(1);}
    void show(JSONObject v,boolean auto){
        String next=v.optString("page"),scope=v.optString("draft");
        boolean change=!next.equals(page)||!scope.equals(draft);
        boolean bottom=content.getHeight()-scroll.getHeight()-scroll.getScrollY()<dp(96);
        if(change){
            content.removeAllViews();edits.clear();root.requestFocus();
            ((android.view.inputmethod.InputMethodManager)getSystemService(INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(root.getWindowToken(),0);
        }
        view=v;draft=scope;page=next;interval=v.optInt("seconds");
        String selected=v.optString("model");if(selected.equals("Host default"))selected="Strata";
        title.setText(chat()?(selected.isEmpty()?"Strata-Sphere":selected):v.optString("title"));
        host.setText(v.optString("host"));host.setVisibility(chat()&&connected()?View.VISIBLE:View.GONE);
        surface.setBackground(panel(GLASS,18,EDGE));heading.setVisibility(chat()?View.VISIBLE:View.GONE);
        footer.setVisibility(chat()?View.VISIBLE:View.GONE);composer.setVisibility(chat()?View.VISIBLE:View.GONE);
        status.setText(!v.optString("status").isEmpty()?v.optString("status"):v.optString("phase"));
        status.setVisibility(chat()&&status.length()>0?View.VISIBLE:View.GONE);
        if(chat()){
            model.setText((selected.isEmpty()?"Choose LLM":selected)+" ▾");
            agent.setText(pretty(v.optString("effort"),"Agent")+" ▾");mode.setText(pretty(v.optString("mode"),"Manual")+" ▾");
            rate.setText(v.optString("rate","— tok/s"));
            if(change){message.setText(drafts.getOrDefault(draft+"/message",""));message.setSelection(message.length());}
            edits.put("message",message);updateSend();
        }
        content.setPadding(dp(6),dp(6),dp(6),dp(6));
        if(v.has("dashboard")){
            content.setGravity(Gravity.TOP);
            try{drawMonitor(v.getJSONObject("dashboard"));}catch(Exception e){Toast.makeText(this,"Could not draw Strata readings",Toast.LENGTH_SHORT).show();}
            schedule();return;
        }
        JSONArray raw=v.optJSONArray("cards"),rows=new JSONArray();HashSet<String> used=new HashSet<>();
        if(chat())used.add("message");
        for(int i=0;i<raw.length();i++){
            JSONObject row=raw.optJSONObject(i);if(row==null)continue;
            if(chat()&&row.optString("input").equals("message"))continue;
            JSONArray buttons=row.optJSONArray("actions");
            if(chat()&&buttons!=null&&buttons.length()>0){
                String op=buttons.optJSONObject(0).optJSONObject("action").optString("op");
                if(op.equals("send")||op.equals("steer"))continue;
            }
            rows.put(row);
        }
        boolean welcome=chat()&&rows.length()==0&&!v.optBoolean("hasSession");
        if(welcome){JSONObject card=action("welcome");try{card.put("welcome",true);card.put("chosen",selected);}catch(Exception ignored){} rows.put(card);}
        content.setGravity(welcome?Gravity.CENTER_VERTICAL:Gravity.TOP);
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
            content.addView(x,i,gap(-1,-2,chat()?4:8));
        }
        while(content.getChildCount()>rows.length())content.removeViewAt(content.getChildCount()-1);
        edits.keySet().retainAll(used);
        if(chat()&&(change||bottom||v.optBoolean("clear")))scroll.post(()->scroll.scrollTo(0,content.getHeight()));
        else if(change)scroll.scrollTo(0,0);
        schedule();
    }
    @Override public void onBackPressed(){
        if(chat())super.onBackPressed();
        else go(page.equals("tuning")?"hardware":page.equals("hardware")?"models":page.equals("network")?"app":page.equals("history")||page.equals("tasks")?"chats":page.equals("planInstall")?"catalog":page.equals("provider")?"providers":
            page.equals("expert")||page.equals("modelFolder")||page.equals("autoTune")||page.equals("providers")||page.equals("catalog")?"models":page.equals("workspaces")?"settings":"turn");
    }
    TextView monitorLabel(String text,int size){return label(text,size,INK,false);}
    private LinearLayout monitorCard(JSONObject model,JSONObject palette)throws Exception{
        LinearLayout panel=layout(true);panel.setBackground(panel(GLASS,12,EDGE));panel.setPadding(dp(12),dp(12),dp(12),dp(12));
        TextView title=monitorLabel(model.optString("title"),12);title.setTypeface(Typeface.DEFAULT,Typeface.BOLD);title.setLetterSpacing(.06f);panel.addView(title);
        if(model.has("value")){TextView value=monitorLabel(model.optString("value"),23);value.setTypeface(Typeface.DEFAULT,Typeface.BOLD);value.setTextColor(MINT);value.setPadding(0,dp(6),0,0);panel.addView(value);}
        JSONObject drawing=model.optJSONObject("visual");
        if(model.optString("kind").equals("gauge")){
            LinearLayout detail=layout(false);detail.setBaselineAligned(false);detail.setGravity(Gravity.TOP);
            TextView note=monitorLabel(model.optString("caption"),12);note.setTextColor(DIM);note.setPadding(0,dp(6),dp(8),0);detail.addView(note,new LinearLayout.LayoutParams(0,-2,1));
            if(drawing!=null){Diagram diagram=new Diagram(this,drawing,palette,event->go("monitor"));detail.addView(diagram,new LinearLayout.LayoutParams(dp(112),-2));}
            panel.addView(detail,new LinearLayout.LayoutParams(-1,-2));
            return panel;
        }
        if(drawing!=null){Diagram diagram=new Diagram(this,drawing,palette,event->go("monitor"));panel.addView(diagram,new LinearLayout.LayoutParams(-1,-2));}
        JSONArray legend=model.optJSONArray("legend");if(legend!=null)for(int i=0;i<legend.length();i++){JSONObject item=legend.getJSONObject(i);TextView text=monitorLabel("● "+item.optString("label"),12);text.setTextColor(Color.parseColor(palette.optString(item.optString("color"),"#A2BCC5")));panel.addView(text);}
        TextView note=monitorLabel(model.optString("caption"),12);note.setTextColor(DIM);note.setPadding(0,dp(6),0,0);panel.addView(note);
        return panel;
    }
    void drawMonitor(JSONObject data)throws Exception{
        int y=scroll.getScrollY();content.removeAllViews();
        JSONObject palette=new JSONObject().put("accent",color(MINT)).put("ink",color(INK)).put("muted",color(DIM)).put("border",color(EDGE)).put("success","#0f97ff").put("warning",color(WARM));
        content.addView(label(data.optString("subtitle"),13,DIM,false),gap(-1,-2,6));
        content.addView(label("Recent host samples",12,DIM,false),gap(-1,-2,8));
        LinearLayout ranges=layout(false);
        for(int n:new int[]{5,10,25,50}){
            Button b=plain(Integer.toString(n),()->{try{submit(action("window").put("window",n),false);}catch(Exception ignored){}});
            boolean active=data.optInt("window")==n;b.setTextColor(active?ON:INK);b.setBackground(panel(active?MINT:GLASS,8,EDGE));
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,-2,1);lp.setMargins(dp(2),dp(4),dp(2),dp(8));ranges.addView(b,lp);
        }
        content.addView(ranges);content.addView(monitorCard(data.getJSONObject("live"),palette));
        for(String k:new String[]{"gauges","cards"}){
            JSONArray entries=data.getJSONArray(k);
            for(int i=0;i<entries.length();i++){content.addView(monitorCard(entries.getJSONObject(i),palette),gap(-1,-2,8));}
        }
        scroll.post(()->scroll.scrollTo(0,y));
    }
    String color(int c){return String.format(Locale.ROOT,"#%06x",c&0xffffff);}
    @Override protected void onResume(){super.onResume();visible=true;Updates.resume(this);schedule();}
    @Override protected void onPause(){visible=false;clock.removeCallbacks(poll);super.onPause();}
    @Override protected void onDestroy(){closed=true;clock.removeCallbacks(poll);worker.shutdown();super.onDestroy();}
}
