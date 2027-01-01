#--- {"why":"the newline after `a` is the one after the comment, so the directive is for its line only"}
a\
# rubocop:disable Style/StringLiterals
"b"
#--- {"source":"\ufeff# rubocop:disable Style/StringLiterals\n\"b\"\n"}
#--- {"source":"\ufeff# rubocop:disable-next Style/StringLiterals\n\"b\"\n\"b\"\n"}
#---
x = ["a\
" # rubocop:disable Style/StringLiterals
]
"b"
#--- {"source":"#\n\ufeff# rubocop:disable Style/StringLiterals\n\"b\"\n"}
