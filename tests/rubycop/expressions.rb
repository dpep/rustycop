"abc"[0]
"abc"[-1]
"abc"[3]
"abc"[1..]
"abc"[1...-1]
"abc"[3..]
"abc"[4..]
"abc"[-5..]
"abc"[2..1]
"abc"["bc"]
"abc"["x"]
"abc"[/b./]
"héllo"[1]
"héllo"[1..2]
"héllo".length
"a" + "b"
"ab" * 3
"ab" * 0
"%s and %s" % %w[a b]
"%s" % "x"
"%s" % :x
"%d%%" % 5
"%<a>s %{b}" % { a: 1, b: nil }
format("%<n>s", n: [1, :b, "c"])
format("%s", "a")
"#{1} #{nil} #{:a} #{"b"} #{[1, nil, :a, "b"]} #{true}"
"abc".start_with?("x", "a")
"abc".start_with?
"abc".end_with?("bc")
"abc".include?("b")
"abc".match?(/B/i)
:abc.match?(/b/)
"abc".match?(/^b/)
"a\nbc".match?(/^b/)
"abc" =~ /c/
"éc" =~ /c/
"abc" =~ /x/
/(?<x>b)(?<y>c)?/.match("ab")[:x]
/(b)(c)?/.match("ab")[2]
"abc".match(/b(.)/)[1]
"abc".sub("b", "x")
"abcb".gsub("b", "x")
"abcb".gsub(/b/, "[\\0]")
"abcb".gsub(/(b)(c)?/, "\\2\\1")
"abc".gsub(/x*/, "-")
"abc".gsub(/b*/, "-")
"abc".gsub("", "-")
"abc".sub(/x*/, "-")
"abc".sub(/^/, "\\\\")
"abcb".gsub(/b/) { |found| found.upcase }
"a,b,,".split(",")
"a,b,,".split(",", 2)
"".split(",")
",a".split(",")
" a b ".strip
" a b ".lstrip
"\n a b\t\n".rstrip
"a\n\n".chomp
"a\r\n".chomp
"a\r".chomp
"aBc".downcase
"aBc".upcase
"aBC dE".capitalize
"".capitalize
"abc".delete_prefix("a")
"abc".delete_suffix("x")
"12a".to_i
" 7".to_i
"x".to_i
"".empty?
"a\nb\n".lines
"abc".to_sym
:abc.to_s
:abc.length
:abc == "abc"
"abc" == "abc"
1 == 1.0
[1, 2] == [1, 2]
[1, 2] == [1, 2.0]
nil == false
nil.to_a
nil.to_s
nil.nil?
!nil
1 + 2 * 3 - 4
-3.succ
5 > 4
5 <= 4
0.zero?
[1, 2, 3][1]
[1, 2, 3][-1]
[1, 2, 3][5]
[1, 2, 3][1..]
[1, 2, 3][0, 2]
[1, 2, 3][3, 2]
[1, 2, 3][4, 2]
[1, 2, 3].first
[1, 2, 3].first(2)
[1, 2, 3].last(2)
[].first
[].last
[1, 2] + [3]
[1, 2, 2, 3] - [2]
[1, 2, 1] | [3, 2]
[1, 2, 1] & [1]
[1, [2, [3]]].flatten
[1, nil, 2].compact
[1, 2, 1].uniq
[3, 1, 2].sort
%w[b a].sort
[].sort
[3, 1, 2].max
[3, 1, 2].min
[].max
[1, 2, 3].reverse
[1, :a, "b", nil].join("-")
[].join
[1, 2].include?(2.0)
[1, 2, 3].index(2)
[1, 2, 3].index { |n| n > 2 }
[1, 2, 3].count
[1, 2, 3].count { |n| n > 1 }
[1, 2, 3].sum
[1, 2, 3].take(2)
[1, 2, 3].drop(2)
[1, 2].intersect?([2])
[nil, false].any?
[nil, false].none?
[nil, 1].one?
[].all?
[nil, 1].all?
[1, 2, 3].map { |n| n * 2 }
[[1, 2], [3, 4]].map { |a, b| a + b }
[[1, 2], [3, 4]].map { |a| a }
[[1, 2], 3].map { |a, b| [a, b] }
[1, 2].map { _1 + 1 }
[[1, 2]].map { _1 }
[[1, 2]].map { [_2, _1] }
[1, 2].map { it + 1 }
[1, 2, 3].select { |n| n > 1 }
[1, 2, 3].reject { |n| n > 1 }
[1, 2, 3].partition { |n| n > 1 }
[1, 2, 3].find { |n| n > 1 }
[1, 2, 3].detect { |n| n > 5 }
[1, 2, 3].take_while { |n| n < 3 }
[1, nil, 3].filter_map { |n| n }
[1, 2].flat_map { |n| [n, [n]] }
%w[bb a].sort_by { |text| text.length }
%w[b a].map(&:upcase)
%w[a b].each_with_index.map { |text, n| "#{n}#{text}" }
%w[a b].each_with_index.to_a
%w[a b].each_with_object([]) { |text, list| list << text.upcase }
[1, 2, 3].each { |n| break n if n > 1 }
[1, 2, 3].each { |n| next if n > 1 }
[1, 2, 3].map { |n| next 0 if n > 1; n }
(1..3).include?(2)
(1...3).include?(3)
(1..).include?(7)
%i[a b].to_set.include?(:a)
Set.new(%i[a b]).size
Set[:a, :a].size
(%i[a b].to_set + [:c]).size
%i[a b].include?("a")
[1, *[2, 3], *nil]
(a = 1; b = a; a += 1; [a, b])
(a, b = [1, 2, 3]; [b, a])
(a, b = 1; [a, b])
(a = nil; a ||= 2; a &&= a + 1; a)
(list = []; other = list; other << 1; list)
(n = 0; n += 1 while n < 5; n)
(n = 0; until n == 3 do n += 1 end; n)
(sum = 0; [1, 2].each { |n| sum += n }; sum)
([1, 2].each { |n| seen = seen ? "old" : "new"; break seen if n == 2 })
case "abc" when /x/ then 1 when String then 2 end
case :b when :a, :b then 1 else 2 end
case 5 when 1..3 then :low when 4.. then :high end
case when nil then 1 else 2 end
if nil then 1 end
(1 if false)
(nil && 1)
(false || nil)
(1 and 2)
1.is_a?(Integer)
"a".is_a?(Symbol)
"a".then { |text| text + "b" }
"a\"b\\\n".inspect
"".nil?
/a#{"b"}c/.source
"xabcx".match?(/a#{"B"}c/i)
"a b"[/a (?<second>.)/]
{ a: 1, 'b' => [2] }[:a]
{ a: 1 }['a']
{ a: 1, a: 2 }.size
{ a: 1 }.fetch(:b, 3)
{ a: 1 }.fetch(:b) { |key| key.to_s }
{ a: { b: [5, 6] } }.dig(:a, :b, 1)
{ a: nil }.dig(:a, :b)
{ a: 1, b: 2 }.key?(:b)
{ a: 1, b: 2 }.map { |key, value| "#{key}#{value}" }
{ a: 1, b: 2 }.map { |pair| pair }
{ a: 1, b: 2 }.map { _1 }
{ a: 1, b: 2 }.map { it.first }
{ a: 1, b: 2 }.select { |key| key == :a }.keys
{ a: 1, b: 2 }.select { |key, value| value == 2 }.values
{ a: 1, b: 2 }.reject { _1 == :a }.to_a
{ a: 1, b: 2 }.find { |key, value| value > 1 }
{ a: 1, b: 2 }.any? { |key, value| value > 1 }
{ a: 1, b: 2 }.count { |pair| pair.last > 1 }
{ a: 1, b: 2 }.sum { |key, value| value }
{ a: 1, b: 2 }.each_with_index.map { |(key, value), index| [key, value, index] }
{ a: 1, b: 2 }.each_with_object([]) { |(key, value), all| all << value << key }
{ a: 1, b: 2 }.partition { |key, value| value == 1 }
{ a: 1, b: 2 }.sort_by { |key, value| -value }
{ a: 1, b: 2 }.flat_map { |key, value| [key] * value }
{ a: 1, b: 2 }.filter_map { |key, value| key if value == 2 }
{ a: 1, b: 2 }.min_by { |key, value| value }
{ a: 1, b: 2 }.transform_values { |value| value + 1 }.values
{ a: 1, b: 2 }.to_h { |key, value| [value, key] }[1]
{ a: 1 }.merge({ b: 2 }, { a: 3 }).to_a
{ a: 1, **{ b: 2 } }.keys
{ a: 1 }.each { |key, value| key } == { a: 1 }
{ a: 1, b: 2 } == { b: 2, a: 1 }
{ a: 1 } == { a: 2 }
{ [1, 'a'] => 1 }[[1, 'a']]
{ 1 => :a }[1.0]
{}.empty? && {}.none?
{ a: 1 }.first
{ a: 1, b: 2 }.include?(:a)
%w[a bb cc].group_by(&:size).to_a
%w[a bb cc].group_by { |text| text[0] }.values
%w[a b a].tally.to_a
%w[a b].zip([1]).to_h.to_a
%w[a b].each_with_index.to_h.to_a
Hash.new(0)[:a]
Hash.new { |hash, key| hash[key] = key.to_s * 2 }[:a]
Hash.new { |hash, key| hash[key] = [] }.then { |hash| hash[:a] << 1; hash[:a] << 2; hash.to_a }
[1, 2, 3].then { |list| [list.pop, list.shift, list] }
[1, 2].push(3, 4).concat([5]).unshift(0)
[3, 1, 2].reverse_each.map { |n| n * 2 }
[3, 1, 2].max_by { |n| n }
[1, 2, 3, 4, 5].each_slice(2).to_a
[1, 2, 3, 4].each_cons(3).to_a.map(&:sum)
[1, 'a', :b, nil].grep(String)
%w[ab cd].grep(/b/) { |text| text.upcase }
[1, 2, 3].drop_while { |n| n < 2 }
[1, 2, 3].sum { |n| n * 2 }
%w[a b c].uniq { |text| text == 'c' }
[[1, 2], [3, 4]].map { |a, b| a + b }
[[1, [2, 3]]].map { |a, (b, c)| [a, b, c] }
[[1, 2, 3]].map { |a, *b| [a, b] }
[[1, 2, 3]].map { |*a, b| [a, b] }
[[1, 2, 3]].map { |*a| a }
[[1], [2, 3]].map { |a, *, b| [a, b] }
[1, 2].each_with_object([]) { _2 << _1 }
[[3, 'c'], [1, 'a']].sort
[[1, [5]]].dig(0, 1, 0)
['a', *[1, 2], *nil].size
File.basename('/a/b_spec.rb')
File.basename('/a/b_spec.rb', '.rb')
File.basename('a/b.c.rb', '.*')
File.basename('/a/.rb', '.*')
File.basename('a/b/')
File.basename('/')
File.extname('/a.b/c')
File.extname('/a.b/c.rb')
File.extname('.bashrc')
File.extname('a.')
File.dirname('/a/b.rb')
File.dirname('b.rb')
File.dirname('/b.rb')
File.dirname('a//b')
File.join('a', 'b', 'c.rb')
File.join('a/', '/b')
File.join('a/', 'b')
File.join('', 'b')
Regexp.escape("a.b c-d_[e]\n#")
'añb'.bytesize
'a'.valid_encoding?
'añ'.chars
'a1b22'.scan(/\d+/)
'a1b22'.scan(/([a-z])(\d)/)
'a-b'.tr('ab', 'xy')
'abc'.tr('abc', 'x')
'Abc'.casecmp?('aBC')
'añb'.index('b')
'abc'.start_with?(/b/)
'abc'.start_with?(/a./)
'%<a>s-%<b>d' % { a: 'x', b: 2 }
'%{a}' % { a: 'x' }
[1, 2].dup << 3
case :b when *%i[a b] then 1 else 2 end
case 'x' when *%w[a b], 'c' then 1 else 2 end
[1, [2]].eql?([1, [2]])
{ a: 1 }.is_a?(Hash)
%w[a b].each_with_index.select { |text, index| index == 1 }
nil.to_h.keys
[1.0, 0.5, -3.25, 100.0, 0.0].map(&:to_s)
Array(nil) + Array([1, 2]) + Array('a') + Array(:b) + Array(Set[3])
Integer(4)
[[1, 2], [3], [1, 2]].group_by(&:itself).to_a
nil.respond_to?(:receiver)
nil.respond_to?(:to_a)
/b(c)/.match(:abcd)[1]
%w[a b].map.with_index { |name, n| "#{name}#{n}" }
%w[a b].map.with_index(1) { |name, n| [n, name] }
%w[a b].map.with_index { |name| name }
[3.0, 2.5, -1.0].map { |n| [n > 2, n <= 2.5, n < -1.0, n >= 3] }
[2 > 1.5, 2 < 1.5]
1.5.is_a?(Float)
(1..2).is_a?(Range)
nil.is_a?(NilClass)
/(a)(b)?(c)/.match('ac').captures
[-3.abs, 4.abs]
/a/.is_a?(Regexp)
['a', /b/].any?(Regexp)
Set[1, 2].add(2).add(3).to_a
(Set[1] << 2).include?(2)
[Set[1].add?(1), Set[1].add?(2).to_a]
[[1, :a].all?(Integer), [1].all?(Integer), [1].none?(Symbol), [:a].none?(Symbol), [].any?(Integer), [].all?(Integer)]
"a  b".squeeze(" ")
"aab".squeeze("b")
"AB".casecmp("ab")
"a".casecmp("b")
"a-b_c".delete("_")
"  a \n b ".split
"  a \n b ".split(" ")
"abcdef"[2, 3]
"abc"[3, 1]
"abc"[4, 1]
"abc"[-2, 9]
nil.equal?(nil)
:a.equal?(:a)
:a.equal?("a")
-1.negative?
[1, "a", nil].grep_v(String)
[1, 2].tap { |list| list << 3 }
[1, 2].map! { |one| one + 1 }
{ a: 1, b: 2 }.invert.to_a
{ a: 1 }.transform_keys { |key| key.to_s }.to_a
{ a: 1, b: 2 }.values_at(:b, :c)
{ a: 1, b: 2 }.fetch_values(:b, :a)
{ a: 1 }.value?(1)
:a.respond_to?(:str_type?)
"a".respond_to?(:loc)
Regexp.new("b+").match?("abba")
%w[a b].include?("b")
"a1b2"[/([a-z])(\d)/, 2]
"a1b2"[/([a-z])(x)?/, 2]
"a1b2"[/z(\d)/, 1]
"a\nb\n\nc".lines
"".lines
"foo".intern
[1, 2, 4, 5, 7].chunk_while { |a, b| b == a + 1 }.to_a
[].chunk_while { |a, b| a == b }.to_a
[3, 1, 2].lazy.map { |one| one * 2 }.to_a
[3, 1, 2].max
[3, 1, 2].min
[].max
[:[], :[]=, :<=>, :=~, :!, :+@, :a?, :a!, :a=, :@a, :@@a].map(&:inspect)
["a b", "a?=", "1a", "", "a-b", "é", "A", "@1"].map { |name| name.to_sym.inspect }
/(?<n>a)|(?<n>b)/.match("b")[:n]
/(?<n>a)|(?<n>b)/.match("a")[:n]
/(?<n>a)(?<n>b)/.match("ab")[:n]
/(?<n>a)?(?<m>b)/.match("b")[:n]
/b+/.match("éabbc").begin(0)
/b+/.match("éabbc").end(0)
Float::INFINITY > 10
Set.new(%w[a b]) { |name| :"to_#{name}" }.to_a
[[1, 2], [3, 4]].map { |first,| first }
[1, 2].map { |first,| first }
:a.respond_to?(:heredoc?)
[a = [3, 1, 2], a.select! { |n| n > 1 }, a, a.select! { |n| n > 1 }, a]
(1..3).size
(1...3).size
(3..1).size
(3...3).to_a
(-1..2).to_a
"<<~'a-b'".delete("<<~")
"<<-'a-b'".delete("<<-")
"é-è-".delete("-é")
[nil, nil].max
[nil].min
[[nil, 1], [nil, 0]].sort
[1, 1, 2, 3, 3].chunk_while { |a, b| a == b }.map { |run| run.size }
[1, 2, 4].chunk_while { |a, b| b == a + 1 }.each_with_index.map { |run, n| [n, run] }
[1, 2, 3].each_slice(2).map { |some| some.size }
[1, 2, 3].each_slice(2).map { |a, b| [b, a] }
[1, 2, 3].each_cons(2).select { |pair| pair.include?(1) }
[1, 2, 3].each_cons(2).to_a
[*[1, 2, 3].each_slice(2)]
[nil.respond_to?(:line), nil.respond_to?(:loc), nil.respond_to?(:to_a), nil.respond_to?(:receiver)]
[File.join(["a", "b/", "/c"]), File.join([]), File.join(["a"])]
[%w[a b].to_set - %w[b c], %w[a b].to_set - Set[:a]].map(&:to_a)
[0.nonzero?, 3.nonzero?, -1.nonzero?]
'a"b'.gsub('"', '\"')
'abc'.sub(/b/, '<\0\&\q\e>')
'abc'.sub('b', '\\')
"ÉÀ Σσς Ж".downcase
"éà ßŉ ж".upcase
"İI 日本 – É".downcase == "i̇i 日本 – é"
[(1..3).cover?(3), (1...3).cover?(3), (1..).cover?(0)]
[%i[a b c].difference(%i[b x]), [1, 2].difference([])]
['abc'.sub(/a(b)/, '[\&]'), 'abc'.sub(/a(b)/, '[\1]')]
[{ a: 1, b: 2, c: 2 }.key(2), { a: 1 }.key(3), { a: 1, b: 2 }.invert.fetch_values(2, 1)]
