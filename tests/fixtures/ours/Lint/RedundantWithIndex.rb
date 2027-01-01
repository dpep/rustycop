#--- {"ruby":"3.4"}
é.each_with_index { |a| a }
a.each_with_index { |b, i| b }
a.each_with_index { |b,| b }
a.each_with_index { |(b, c)| b }
a.each_with_index { |*b| b }
a.each_with_index { }
each_with_index { |b| b }
a.each.with_index(1) { |b| b }
a.with_index { |b| b }
a&.each&.with_index { _1 }
a.each.with_index { _2 }
a.each.with_index { it }
é { 1 }.with_index do |b| end
super { |a| a }
