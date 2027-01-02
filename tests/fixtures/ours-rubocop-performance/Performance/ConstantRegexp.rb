#---
/#{A}/
/a#{A}b#{B::C}/i
/#{A}/o
/#{A}#{b}/
/#{}/
/#{A}#{}/
/#{Regexp.escape(A)}/
/#{Regexp.escape(a)}/
/#{::Regexp.escape(A)}/
/#{Regexp.escape(A, B)}/
/#{A; B}/
/a/
/#@a/
/#@a#{A}/
A = /#{B}/
A = [/#{B}/].map { /#{C}/ }
a ||= /#{B}/
a &&= /#{B}/
@a = /#{B}/
%r{#{A}}x
/#{A}/ =~ a
