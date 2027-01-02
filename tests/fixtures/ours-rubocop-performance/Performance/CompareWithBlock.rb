#---
a.sort { |b, c| b.d <=> c.d }
a.sort! { |b, c| b.d <=> c.d }
a.min { |b, c| b[:d] <=> c[:d] }
a.max { |b, c| b['d'] <=> c['d'] }
a.minmax { |b, c| b[1] <=> c[1] }
a.sort { |b, c| b[d] <=> c[d] }
a.sort { |b, c| b[1] <=> c[2] }
a.sort { |b, c| b[1, 2] <=> c[1, 2] }
a.sort { |b, c| b.d(1) <=> c.d(1) }
a.sort { |b, c| b.d <=> c.e }
a.sort { |b, c| c.d <=> b.d }
a.sort { |b, c| b <=> c }
a.sort { |b, c| b&.d <=> c&.d }
a&.sort { |b, c| b.d <=> c.d }
sort { |b, c| b.d <=> c.d }
a.sort(1) { |b, c| b.d <=> c.d }
a.sort { _1.d <=> _2.d }
a.sort { |b, c, d| b.d <=> c.d }
a.max(1) { |b, c| b.d <=> c.d }
a.sort { |b, c| -b <=> -c }
a.sort do |b, c|
  b.d? <=> c.d?
end
