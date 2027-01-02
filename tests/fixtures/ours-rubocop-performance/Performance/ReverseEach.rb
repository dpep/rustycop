#---
a.reverse.each { |b| b }
a.reverse.each
a&.reverse&.each { |b| b }
reverse.each { |b| b }
a.reverse(1).each
a.reverse.each(1)
b = a.reverse.each { |c| c }
b(a.reverse.each { |c| c })
b { a.reverse.each { |c| c } }
b do
  a.reverse.each { |c| c }
end
b&.c(a.reverse.each { |c| c })
def b
  return a.reverse.each { |c| c }
end
def b = a.reverse.each { |c| c }
@b ||= a.reverse.each { |c| c }
b, c = a.reverse.each { |c| c }
a.reverse.each { |c| c }.d
[a.reverse.each { |c| c }]
a
  .reverse
  .each { |b| b }
