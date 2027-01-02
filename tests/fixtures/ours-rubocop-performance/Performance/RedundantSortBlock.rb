#---
a.sort { |b, c| b <=> c }
a.sort { |b, c| c <=> b }
a.sort { _1 <=> _2 }
a.sort { _2 <=> _1 }
a.sort(1) { |b, c| b <=> c }
a&.sort { |b, c| b <=> c }
sort { |b, c| b <=> c }
a.sort! { |b, c| b <=> c }
a.sort { |b, c, d| b <=> c }
a.sort { |b, c;d| b <=> c }
a.sort { |b, (c, d)| b <=> c }
a.sort { |b, c| b.<=>(c, 1) }
a.sort { |b, c| (b <=> c) }
a.sort { |b, c| b&.<=>(c) }
a.sort { |_a, _a| _a <=> _a }
a.sort { _1 <=> _3 }
a.sort { }
a.sort do |b, c|
  b <=> c
end
