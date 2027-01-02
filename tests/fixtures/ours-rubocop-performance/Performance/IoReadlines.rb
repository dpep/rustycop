#---
IO.readlines('a').each { |b| b }
File.readlines('a').map { |b| b }
::File.readlines('a').map { |b| b }
A::File.readlines('a').map { |b| b }
StringIO.readlines('a').map { |b| b }
File.readlines('a').each_slice(2)
file.readlines.each { |b| b }
file.readlines.each
file.readlines(chomp: true).map(&:b)
file.readlines(1, chomp: true).each_slice(2) { |b| b }
file&.readlines.map(&:b)
file.readlines&.map(&:b)
file.readlines.size
file.readlines.each_line
readlines.map(&:b)
readlines(1).each
file.readlines
  .select { |b| b }
  .map(&:c)
