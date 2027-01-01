#---
foo bar { |a| a }
foo bar { _1 }
foo.baz bar { a }
foo&.baz bar { a }
foo 1, bar { a }
foo bar.baz { a }
foo bar(1) { a }
foo bar 1 do a end
foo(bar { a })
foo bar { a }, 1
foo == bar { a }
foo + bar { a }
foo.baz = bar { a }
foo = bar { a }
foo[bar { a }]
foo[1] = bar { a }
foo -> { a }
foo lambda { a }
foo proc { a }
foo Proc.new { a }
foo Class.new { a }
foo a: bar { a }
foo !bar { a }
super bar { a }
foo  bar { a }
foo.  baz   bar { a }
#---
# `do` goes to the outer one.
foo bar.map do |a| a end
foo bar.each do |a| a end
foo bar.each_with_index do |a| a end
foo bar.size do |a| a end
foo bar.map(1) do |a| a end
foo bar.map.size do |a| a end
foo 1, bar.map do |a| a end
foo bar.map, 1 do |a| a end
foo(bar.map) do |a| a end
foo = bar.map do |a| a end
foo.baz bar.map do |a| a end
foo&.baz bar.map do |a| a end
foo bar&.map do |a| a end
foo a: bar.map do |a| a end
foo [bar.map] do |a| a end
foo x = bar.map do |a| a end
foo bar.map do end
foo bar.map do _1 end
foo map do |a| a end
super bar.map do |a| a end
#--- {"config": {"AllowedMethods": ["bar", "map"], "AllowedPatterns": ["^ba[zq]"]}}
foo bar { a }
foo bar.x { a }
foo baz { a }
foo baz.x { a }
foo x.baz { a }
foo qux { a }
foo a.map do |b| b end
foo a.each do |b| b end
foo baq.each do |b| b end
