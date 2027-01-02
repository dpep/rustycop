#---
a.downcase == 'b'
a.upcase != "b#{c}"
a.upcase != "b"
a.downcase.eql?('b')
'b' == a.downcase
('b') == a.downcase
a.downcase == ('b')
a.downcase == %(b)
a.downcase == %[b]
a.downcase == b.downcase
a.downcase == b.upcase
a.downcase(:fold) == b.downcase
a.downcase == b.downcase(:fold)
a.downcase(:fold) == 'b'
a.downcase == b
a&.downcase == 'b'
a.downcase&.==('b')
a.downcase.==('b', 'c')
!a.downcase.eql?(b.downcase)
a.downcase == (b.downcase)
a.downcase == ('b'; 'c')
a.downcase == 'b' 'c'
