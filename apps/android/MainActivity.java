package dev.nosedive.mobile;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.speech.*;
import android.speech.tts.*;
import android.view.View;
import android.webkit.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import org.json.*;

public final class MainActivity extends Activity {
    private static final String ROOT="https://appassets.androidplatform.net/";
    private WebView web;
    private TextToSpeech speech;
    private SpeechRecognizer mic;
    private boolean ready, visible;
    private JSONObject pending;
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private String token;

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        web=new WebView(this);
        web.setBackgroundColor(0xfff7fbf9);
        getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR|View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        android.widget.FrameLayout shell=new android.widget.FrameLayout(this);
        shell.addView(web);
        shell.setOnApplyWindowInsetsListener((view,insets)->{
            if(Build.VERSION.SDK_INT>=30){
                android.graphics.Insets bars=insets.getInsets(android.view.WindowInsets.Type.systemBars()|android.view.WindowInsets.Type.ime()|android.view.WindowInsets.Type.displayCutout());
                view.setPadding(bars.left,bars.top,bars.right,bars.bottom);
            }
            return insets;
        });
        WebSettings settings=web.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        web.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest r){return true;}
            @Override public WebResourceResponse shouldInterceptRequest(WebView view,WebResourceRequest r){
                String url=r.getUrl().toString();
                if(url.startsWith(ROOT)){
                    String path=url.substring(ROOT.length());
                    if(path.matches("index\\.html|assets/[a-zA-Z0-9_-]+\\.(css|js|png)")){
                        String mime=path.endsWith(".png")?"image/png":path.endsWith(".js")?"application/javascript":path.endsWith(".css")?"text/css":"text/html";
                        try{
                            Map<String,String> h=Collections.singletonMap("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; base-uri 'none'; frame-src 'none'");
                            return new WebResourceResponse(mime,"UTF-8",200,"OK",h,getAssets().open(path));
                        }catch(IOException ignored){}
                    }
                }
                return new WebResourceResponse("text/plain","UTF-8",403,"Denied",Collections.emptyMap(),null);
            }
        });
        web.addJavascriptInterface(new Mobile(),"NosediveAndroid");
        setContentView(shell);
        web.loadUrl(ROOT+"index.html");
        speech=new TextToSpeech(this,status->ready=status==TextToSpeech.SUCCESS);
    }

    private void emit(String type,Object value){
        runOnUiThread(()->{
            if(web==null)return;
            try{
                JSONObject data=new JSONObject().put("type",type).put("value",value);
                web.evaluateJavascript("window.dispatchEvent(new CustomEvent('nose',{detail:"+data+"}))",null);
            }catch(JSONException ignored){}
        });
    }
    private final class Mobile {
        @JavascriptInterface public String profile(String role,String name,String save){
            if(!role.matches("nose|dash|pip|sage|poppy|echo|bot-[0-9a-f]{32}")||!name.matches("(heart|memory)\\.md"))return null;
            File folder=new File(getFilesDir(),"nose/"+role);
            File path=new File(folder,name);
            if(!folder.isDirectory()&&!folder.mkdirs())return null;
            try{
                if(!path.exists()&&save==null)save=name.equals("memory.md")?"":(role.startsWith("bot-")?"Follow my selected style and personal preferences.":"I am "+role+", a Nose assistant. "+("pip".equals(role)?"Be concise.":"sage".equals(role)?"Teach step by step.":"echo".equals(role)?"Make a prioritized plan.":"poppy".equals(role)?"Brainstorm imaginative ideas.":"Be warm and practical."));
                if(save!=null){
                    byte[] bytes=save.getBytes(StandardCharsets.UTF_8);
                    if(bytes.length>4096)return null;
                    try(FileOutputStream out=new FileOutputStream(path)){out.write(bytes);}
                    return save;
                }
                if(path.length()>4096)return null;
                try(DataInputStream src=new DataInputStream(new FileInputStream(path))){
                    byte[] bytes=new byte[(int)path.length()];src.readFully(bytes);
                    return new String(bytes,StandardCharsets.UTF_8);
                }
            }catch(IOException e){return null;}
        }
        // Custom bots only. Built-in companions keep their notes.
        @JavascriptInterface public boolean remove(String role){
            if(!role.matches("bot-[0-9a-f]{32}"))return false;
            File folder=new File(getFilesDir(),"nose/"+role);
            for(String name:new String[]{"heart.md","memory.md"}){
                File path=new File(folder,name);
                if(path.exists()&&!path.delete())return false;
            }
            return !folder.exists()||folder.delete();
        }
        @JavascriptInterface public void request(String action,String body){
            if(body.length()>4096)return;
            runOnUiThread(()->{
                if(!visible)return;
                try{
                    JSONObject data=new JSONObject(body);
                    switch(action){
                        case "device":
                            String op=data.optString("op");
                            String text=data.optString("body").trim();
                            boolean content=Arrays.asList("maps","share","web","event").contains(op);
                            if(content&&(text.isEmpty()||text.length()>2000)){emit("deviceError",false);return;}
                            Intent intent;
                            if("wifi".equals(op))intent=new Intent(android.provider.Settings.ACTION_WIFI_SETTINGS);
                            else if("sound".equals(op))intent=new Intent(android.provider.Settings.ACTION_SOUND_SETTINGS);
                            else if("calendar".equals(op))intent=new Intent(Intent.ACTION_VIEW,android.provider.CalendarContract.CONTENT_URI.buildUpon().appendPath("time").appendPath(Long.toString(System.currentTimeMillis())).build());
                            else if("maps".equals(op))intent=new Intent(Intent.ACTION_VIEW,android.net.Uri.parse("geo:0,0?q="+android.net.Uri.encode(text)));
                            else if("web".equals(op))intent=new Intent(Intent.ACTION_WEB_SEARCH).putExtra(android.app.SearchManager.QUERY,text);
                            else if("share".equals(op))intent=Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT,text),null);
                            else if("event".equals(op))intent=new Intent(Intent.ACTION_INSERT,android.provider.CalendarContract.Events.CONTENT_URI).putExtra(android.provider.CalendarContract.Events.TITLE,text);
                            else return;
                            String[] labels="tr".equals(data.optString("lang"))?new String[]{"Wi-Fi ayarlarını aç","Ses ayarlarını aç","Takvimi aç","Haritada ara","Web’de ara","Paylaşım menüsünü aç","Etkinlik taslağı oluştur"}:new String[]{"Open Wi-Fi settings","Open sound settings","Open calendar","Search maps","Search the web","Open share menu","Draft an event"};
                            int index=Arrays.asList("wifi","sound","calendar","maps","web","share","event").indexOf(op);
                            new android.app.AlertDialog.Builder(MainActivity.this)
                                .setTitle("Nose · Android").setMessage(labels[index]+(content?"\n\n"+text:""))
                                .setNegativeButton(android.R.string.cancel,null)
                                .setPositiveButton(android.R.string.ok,(dialog,which)->{
                                    try{startActivity(intent);}catch(android.content.ActivityNotFoundException|SecurityException ex){emit("deviceError",false);}
                                }).show();
                            break;
                        case "chat": case "pair": case "preview": case "disconnect": io.execute(()->bridge(action,data));break;
                        case "stop": stopMic();speech.stop();break;
                        case "finish": if(mic!=null)mic.stopListening();break;
                        case "say": say(data);break;
                        case "listen":
                            if(checkSelfPermission(Manifest.permission.RECORD_AUDIO)!=PackageManager.PERMISSION_GRANTED){
                                pending=data;
                                requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO},17);
                            }else listen(data);
                            break;
                    }
                }catch(Exception ex){stopMic();emit("unavailable",false);}
            });
        }
    }
    @Override public void onRequestPermissionsResult(int code,String[] names,int[] grants){
        super.onRequestPermissionsResult(code,names,grants);
        if(code==17){
            JSONObject data=pending;pending=null;
            if(data!=null&&grants.length==1&&grants[0]==PackageManager.PERMISSION_GRANTED){
                web.post(()->{if(visible)listen(data);});
            }else emit("unavailable",false);
        }
    }
    private Locale locale(JSONObject data){
        return "tr".equals(data.optString("lang"))?Locale.forLanguageTag("tr-TR"):Locale.US;
    }
    private void say(JSONObject data){
        if(!ready){emit("unavailable",false);return;}
        Locale lang=locale(data);
        Set<Voice> voices=speech.getVoices();
        Voice best=null;
        if(voices!=null)for(Voice v:voices){
            if(!lang.getLanguage().equals(v.getLocale().getLanguage()))continue;
            if(!data.optBoolean("online")&&v.isNetworkConnectionRequired())continue;
            if(best==null||v.getQuality()>best.getQuality())best=v;
        }
        if(best==null||speech.setVoice(best)!=TextToSpeech.SUCCESS){emit("unavailable",false);return;}
        String role=data.optString("role");
        speech.setPitch("pip".equals(role)?1.15f:"sage".equals(role)?.92f:"poppy".equals(role)?1.09f:"echo".equals(role)?.96f:1f);
        speech.setSpeechRate("sage".equals(role)?.88f:1f);
        if(speech.speak(data.optString("text"),TextToSpeech.QUEUE_FLUSH,null,"nose")==TextToSpeech.ERROR)emit("unavailable",false);
    }
    private void stopMic(){
        if(mic!=null){SpeechRecognizer old=mic;mic=null;old.cancel();old.destroy();}
        emit("mic",false);
    }
    private void listen(JSONObject data){
        stopMic();speech.stop();
        boolean online=data.optBoolean("online");
        if(!online&&(Build.VERSION.SDK_INT<31||!SpeechRecognizer.isOnDeviceRecognitionAvailable(this))){
            emit("unavailable",false);return;
        }
        try{
            SpeechRecognizer active=online?SpeechRecognizer.createSpeechRecognizer(this):SpeechRecognizer.createOnDeviceSpeechRecognizer(this);
            mic=active;
            active.setRecognitionListener(new RecognitionListener(){
                public void onReadyForSpeech(Bundle b){if(mic==active)emit("mic",true);}
                public void onRmsChanged(float v){if(mic==active)emit("level",Math.min(1,Math.max(0,v/10)));}
                public void onError(int e){if(mic==active){stopMic();emit("unavailable",false);}}
                public void onResults(Bundle result){
                    if(mic!=active)return;
                    ArrayList<String> text=result.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
                    stopMic();
                    if(text!=null&&!text.isEmpty())emit("text",text.get(0));else emit("unavailable",false);
                }
                public void onBeginningOfSpeech(){}
                public void onBufferReceived(byte[] buffer){}
                public void onEndOfSpeech(){}
                public void onPartialResults(Bundle b){}
                public void onEvent(int event,Bundle b){}
            });
            Intent intent=new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL,RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE,locale(data).toLanguageTag());
            intent.putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE,!online);
            active.startListening(intent);
        }catch(Exception ex){stopMic();emit("unavailable",false);}
    }
    private void bridge(String action,JSONObject input){
        try(Socket socket=new Socket()){
            socket.connect(new InetSocketAddress("127.0.0.1",17846),2200);
            socket.setSoTimeout(action.equals("chat")?95000:2500);
            JSONObject msg=new JSONObject();
            if(action.equals("pair"))msg.put("pair",input.getString("code"));
            else{
                if(token==null)throw new IOException();
                msg.put("token",token).put("mode",action.equals("disconnect")?"close":action);
                if(action.equals("preview")||action.equals("chat"))msg.put("text",input.getString("text"));
            }
            socket.getOutputStream().write((msg+"\n").getBytes(StandardCharsets.UTF_8));
            InputStream in=socket.getInputStream();
            ByteArrayOutputStream out=new ByteArrayOutputStream();
            int ch;
            while((ch=in.read())!=-1&&ch!='\n'&&out.size()<8192)out.write(ch);
            JSONObject res=new JSONObject(out.toString("UTF-8"));
            if(res.optBoolean("model")){emit("model",false);return;}
            if(res.optBoolean("invalid")){emit("invalid",false);return;}
            if(!res.getBoolean("ok"))throw new IOException();
            if(action.equals("pair")){
                token=res.getString("token");emit("paired",true);emit("chatAllowed",res.optBoolean("chat"));
            }else if(action.equals("disconnect")){
                token=null;emit("paired",false);
            }else if(action.equals("chat")){ emit("answer",res.getString("answer")); }else if(!res.getBoolean("executed")){
                emit("preview",new JSONObject().put("verb",res.getString("verb")).put("decision",res.getString("decision")));
            }
        }catch(Exception e){
            token=null;emit("paired",false);if(!action.equals("disconnect"))emit("network",false);
        }
    }
    @Override protected void onPause(){
        visible=false;stopMic();speech.stop();super.onPause();
    }
    @Override protected void onResume(){super.onResume();visible=true;}
    @Override protected void onDestroy(){
        io.shutdownNow();speech.shutdown();web.destroy();web=null;super.onDestroy();
    }
}
