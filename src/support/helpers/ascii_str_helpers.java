static String ascii_upper(String s) {
StringBuilder b = new StringBuilder(s.length()); for (char c : s.toCharArray()) b.append(c >= 'a' && c <= 'z' ? (char) (c - 32) : c); return b.toString(); }
static String ascii_lower(String s) {
StringBuilder b = new StringBuilder(s.length()); for (char c : s.toCharArray()) b.append(c >= 'A' && c <= 'Z' ? (char) (c + 32) : c); return b.toString(); }
static String trim_ascii(String s, boolean start, boolean end) {
int a = 0, z = s.length(); while (start && a < z && " \t\n\f\r".indexOf(s.charAt(a)) >= 0) a++;
while (end && z > a && " \t\n\f\r".indexOf(s.charAt(z - 1)) >= 0) z--; return s.substring(a, z); }
