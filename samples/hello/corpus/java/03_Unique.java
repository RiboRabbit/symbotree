import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

public class Unique {
    public static List<String> unique(List<String> items) {
        Set<String> seen = new HashSet<>();
        List<String> out = new ArrayList<>();
        for (String item : items) {
            if (seen.add(item)) { // first wins
                out.add(item);
            }
        }
        return out;
    }
}
