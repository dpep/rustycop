#---
a.sort { |b, c| c <=> b }
a.sort { |b, c| b <=> c }
a&.sort { |b, c| c <=> b }
a.sort { _2 <=> _1 }
a.sort(1) { |b, c| c <=> b }
a.sort { |_a, _a| _a <=> _a }
a::sort { |b, c| c <=> b }
a.sort do |b, c|
  c <=> b
end.first
