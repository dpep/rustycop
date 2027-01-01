#--- {"ruby":"3.4"}
é { |a| a.é }
a() { |b| b.c }
a(é,) { |b| b.c }
a(1, é) do |b| b.c end
a 1 do |b|
  b.c
end
a&.b { |c| !c }
super { |a| a.b }
super(1) { |a| a.b }
-> (é) { é.b }
-> (a) do
  a.b
end
lambda { |a| a.b }
Proc.new { |a| a.b }
a { _1.b }
a { it.b }
a  (  ) { |b| b.c }
a
  .b { |c| c.d }
#--- {"ruby":"3.4","why":"No such block."}
a { |b, c| b.d }
a { |b,| b.c }
a { |b| b&.c }
a { |b| b.c(1) }
a { |b| b.c { } }
a { |b| c }
a { |*b| b.c }
a { b = 1; c { |d| b.e } }
a { _2.b }
a { _1.b(_2) }
{ a: 1 }.reject { |b| b.c }
{ a: 1 }.map { |b| b.c }
[1].min { |a| a.b }
[1].select { |a| a.b }
define_method(:a) { |b| b.c }
case a
in ->(b) { b.c }
  1
in [->(b) { b.c }, *]
  1
end
a in { b: ->(c) { c.d } }
a => ->(b) { b.c }
b = ->(c) { c.d } in d
#--- {"config":{"AllowComments":true}}
a { |b| # é
  b.c
}
a { |b| b.c } # é
a { |b| b.c
} # é
a do |b| # rubocop:disable Style/SymbolProc
  b.c
end
# rubocop:enable Style/SymbolProc
a(
  # é
  1
) { |b| b.c }
#--- {"config":{"AllowMethodsWithArguments":true,"AllowedMethods":["é"],"AllowedPatterns":["^b"]}}
a(1) { |b| b.c }
a { |b| b.c }
é { |b| b.c }
bcd { |b| b.c }
#--- {"others":{"AllCops":{"ActiveSupportExtensionsEnabled":true}}}
lambda { |a| a.é }
-> (a) { a.b }
proc { |a| a.b }
Proc.new { |a| a.b }
Proc.new(1) { |a| a.b }
::Proc.new { |a| a.b }
A::Proc.new { |a| a.b }
Proc&.new { |a| a.b }
#--- {"ruby":"3.4","why":"On several lines, or near a pattern."}
-> (
  é
) { é.b }
a { |b; c| b.d }
case a
in 1 if ->(b) { b.c }
  1
in 2 then ->(b) { b.c }
end
->(a) { a.b } in c
#--- {"config":{"AllowComments":true},"why":"Turned off inside it, or all around it."}
a do |b|
  # rubocop:disable Style/SymbolProc
  b.c
  # rubocop:enable Style/SymbolProc
end
# rubocop:disable Style/SymbolProc
a do |b|
  # é
  b.c
end
# rubocop:enable Style/SymbolProc
a do |b|
  # é
  b.c
end
# rubocop:disable Style/SymbolProc
#--- {"why":"Brackets are no parentheses."}
a[] { |b| b.c }
a[1] { |b| b.c }
