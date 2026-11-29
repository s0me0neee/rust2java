@SuppressWarnings("unchecked") static List<int[]> str_matches(String s, Object pat, boolean rev) {
List<int[]> out = new ArrayList<>();
if (pat instanceof String p) {
if (!rev) { int i = 0; while ((i = s.indexOf(p, i)) >= 0) { out.add(new int[] {i, i + p.length()}); i += Math.max(1, p.length()); } }
else { int i = s.length(); while (i >= 0 && (i = s.lastIndexOf(p, i - p.length())) >= 0) { out.add(new int[] {i, i + p.length()}); if (p.isEmpty()) i--; } } }
else { Predicate<Character> f = (Predicate<Character>) pat;
for (int k = 0; k < s.length(); k++) { int i = rev ? s.length() - 1 - k : k; if (f.test(s.charAt(i))) out.add(new int[] {i, i + 1}); } }
return out; }
static List<String> str_split(String s, Object pat, boolean inclusive) {
List<String> out = new ArrayList<>(); int start = 0;
for (int[] m : str_matches(s, pat, false)) { out.add(s.substring(start, inclusive ? m[1] : m[0])); start = m[1]; }
if (!inclusive || start < s.length()) out.add(s.substring(start)); return out; }
