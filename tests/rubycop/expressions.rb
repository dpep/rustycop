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
