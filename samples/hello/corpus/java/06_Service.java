public interface Named {
    String name();
}

public class Service implements Named {
    public String name() {
        return "symbotree";
    }
}
