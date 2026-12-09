package be.kjellknapen.haven;

import android.content.ComponentName;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ResolveInfo;
import java.lang.reflect.Method;
import java.util.List;
import org.json.JSONObject;

public final class HavenHome {
    private static Object invoke(Object manager, String name, Class<?>[] types, Object... values) throws Exception {
        Method method = manager.getClass().getMethod(name,types);
        method.setAccessible(true);
        return method.invoke(manager,values);
    }

    public static void main(String[] arguments) throws Exception {
        Class<?> thread = Class.forName("android.app.ActivityThread");
        Method factory = thread.getDeclaredMethod("getPackageManager");
        factory.setAccessible(true);
        Object manager = factory.invoke(null);
        Intent intent = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).addCategory(Intent.CATEGORY_DEFAULT);
        Class<?>[] queryTypes = {Intent.class,String.class,int.class};
        if (arguments.length == 1) {
            ComponentName selected = ComponentName.unflattenFromString(arguments[0]);
            if (selected == null) {
                if (!arguments[0].equals("clear")) throw new IllegalArgumentException("Invalid home activity");
                invoke(manager,"clearPackagePreferredActivities",new Class<?>[]{String.class},"be.kjellknapen.haven");
            } else {
                List<?> candidates = (List<?>)invoke(manager,"queryIntentActivities",queryTypes,intent,null,0);
                ComponentName[] components = new ComponentName[candidates.size()];
                int match = 0;
                boolean found = false;
                for (int i=0;i<candidates.size();i++) {
                    ResolveInfo candidate = (ResolveInfo)candidates.get(i);
                    components[i] = new ComponentName(candidate.activityInfo.packageName,candidate.activityInfo.name);
                    match = Math.max(match,candidate.match);
                    found |= components[i].equals(selected);
                }
                if (!found) throw new IllegalArgumentException("Home activity is unavailable");
                IntentFilter filter = new IntentFilter(Intent.ACTION_MAIN);
                filter.addCategory(Intent.CATEGORY_HOME);
                filter.addCategory(Intent.CATEGORY_DEFAULT);
                invoke(manager,"replacePreferredActivity",new Class<?>[]{IntentFilter.class,int.class,ComponentName[].class,ComponentName.class},filter,match,components,selected);
            }
        }
        ResolveInfo result = (ResolveInfo)invoke(manager,"resolveIntent",queryTypes,intent,null,0);
        JSONObject state = new JSONObject();
        state.put("component",result == null ? JSONObject.NULL : new ComponentName(result.activityInfo.packageName,result.activityInfo.name).flattenToString());
        System.out.println(state.toString());
    }
}
