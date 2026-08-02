import java.util.Map;
import java.util.Optional;

public class Lookup {
    public static Optional<Integer> lookup(Map<String, Integer> table, String key) {
        return Optional.ofNullable(table.get(key));
    }
}
