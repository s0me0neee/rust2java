static List<Integer> trim_ascii_bytes(List<Integer> b, boolean start, boolean end) {
int a = 0, z = b.size(); while (start && a < z && " \t\n\f\r".indexOf(b.get(a)) >= 0) a++;
while (end && z > a && " \t\n\f\r".indexOf(b.get(z - 1)) >= 0) z--; return b.subList(a, z); }
static String esc_ascii(List<Integer> b) { StringBuilder s = new StringBuilder();
for (int x : b) { int c = x & 0xFF; switch (c) {
case '\t' -> s.append("\\t"); case '\r' -> s.append("\\r"); case '\n' -> s.append("\\n");
case '\\' -> s.append("\\\\"); case '\'' -> s.append("\\'"); case '"' -> s.append("\\\"");
default -> { if (c >= 0x20 && c < 0x7f) s.append((char) c); else s.append(String.format("\\x%02x", c)); } } } return s.toString(); }
static List<Map.Entry<String, List<Integer>>> utf8_chunks(List<Integer> b) {
List<Map.Entry<String, List<Integer>>> out = new ArrayList<>(); byte[] a = new byte[b.size()]; for (int k = 0; k < a.length; k++) a[k] = (byte) (int) b.get(k);
int i = 0, n = a.length; while (i < n) { int start = i, bad = 0;
while (i < n) { int c = a[i] & 0xFF; int len = c < 0x80 ? 1 : c >= 0xC2 && c <= 0xDF ? 2 : c >= 0xE0 && c <= 0xEF ? 3 : c >= 0xF0 && c <= 0xF4 ? 4 : 0;
int j = 1; boolean ok = len > 0;
for (; ok && j < len; j++) { if (i + j >= n) { ok = false; break; } int cc = a[i + j] & 0xFF, lo = 0x80, hi = 0xBF;
if (j == 1) { if (c == 0xE0) lo = 0xA0; if (c == 0xED) hi = 0x9F; if (c == 0xF0) lo = 0x90; if (c == 0xF4) hi = 0x8F; }
if (cc < lo || cc > hi) { ok = false; break; } }
if (ok) { i += len; } else { bad = Math.max(1, j); break; } }
String valid = new String(a, start, i - start, java.nio.charset.StandardCharsets.UTF_8);
out.add(Map.entry(valid, new ArrayList<>(b.subList(i, Math.min(n, i + bad))))); i = Math.min(n, i + bad); } return out; }
