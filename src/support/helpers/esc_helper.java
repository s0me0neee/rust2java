static String esc(String s, char mode) {
StringBuilder b = new StringBuilder();
for (char c : s.toCharArray()) {
if (mode == 'u') { b.append("\\u{").append(Integer.toHexString(c)).append('}'); continue; }
switch (c) {
case '\t' -> b.append("\\t"); case '\r' -> b.append("\\r"); case '\n' -> b.append("\\n");
case '\\' -> b.append("\\\\"); case '\'' -> b.append("\\'"); case '"' -> b.append("\\\"");
default -> {
int t = Character.getType(c);
boolean hidden = Character.isISOControl(c) || t == Character.FORMAT || t == Character.UNASSIGNED || t == Character.SURROGATE
|| t == Character.PRIVATE_USE || t == Character.LINE_SEPARATOR || t == Character.PARAGRAPH_SEPARATOR
|| t == Character.NON_SPACING_MARK || t == Character.ENCLOSING_MARK || (t == Character.SPACE_SEPARATOR && c != ' ');
if (mode == 'd' && c == 0) b.append("\\0");
else if (mode == 'e' ? c >= 0x20 && c <= 0x7e : !hidden) b.append(c);
else b.append("\\u{").append(Integer.toHexString(c)).append('}'); } } }
return b.toString(); }
