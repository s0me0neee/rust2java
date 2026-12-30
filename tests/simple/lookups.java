import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.PriorityQueue;

// Records for immutable structs, map lookups and heap pops as nullable locals, Debug as toString.
class Main {
    record Item(String name, long price) {
        public String toString() {
            return "Item { name: " + debug_str(this.name, '"') + ", price: " + this.price + " }";
        }
    }

    enum Size {
        Small,
        Large
    }

    static Size size_of(long price) {
        if (price >= 0L && price <= 9L) {
            return Size.Small;
        } else {
            return Size.Large;
        }
    }

    static String label(Size size) {
        return switch (size) {
            case Small -> "small";
            case Large -> "large";
        };
    }

    public static void main(String[] args) {
        var stock = new HashMap<String, Item>();
        for (Pair item2 : List.of(new Pair("pen", 3L), new Pair("lamp", 40L))) {
            String name = item2.name();
            long price = item2.price();
            stock.put(name, new Item(name, price));
        }

        for (String key : List.of("pen", "desk")) {
            Item item = stock.get(key);
            if (item != null) {
                System.out.println(
                        item.name
                                + " costs "
                                + item.price
                                + " ("
                                + label(size_of(item.price))
                                + ")");
            } else {
                System.out.println("no " + key);
            }
        }
        if (stock.containsKey("lamp")) {
            Item item = stock.get("lamp");
            System.out.println(item);
        }

        var heap = new PriorityQueue<Long>(Comparator.reverseOrder());
        for (long p : List.of(5L, 1L, 9L)) {
            heap.add(p);
        }
        Long top;
        while ((top = heap.poll()) != null) {
            System.out.println(top + " " + size_of(top));
        }
    }

    static String debug_str(String s, char quote) {
        StringBuilder b = new StringBuilder().append(quote);
        s.codePoints()
                .forEach(c -> {
                    boolean other = c != quote && (c == '"' || c == '\'');
                    b.append(other ? Character.toString(c) : esc_char(c));
                });
        return b.append(quote).toString();
    }

    static String esc_char(int c) {
        return switch (c) {
            case 0 -> "\\0";
            case '\t' -> "\\t";
            case '\r' -> "\\r";
            case '\n' -> "\\n";
            case '\\' -> "\\\\";
            case '\'' -> "\\'";
            case '"' -> "\\\"";
            default -> {
                String s = Character.toString(c);
                boolean hidden = (c < ' ' || c > '~') && s.matches("[\\p{C}\\p{Z}\\p{Mn}\\p{Me}]");
                yield hidden ? esc_unicode(c) : s;
            }
        };
    }

    static String esc_unicode(int c) {
        return "\\u{" + Integer.toHexString(c) + "}";
    }

    record Pair(String name, long price) {}
}
