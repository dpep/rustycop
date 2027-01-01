#--- {"source":"é = 1 \nb = 'é'\t \n\u00a0\nc\u3000 \nd\u2028\ne\f\n  \n \t\n"}
#--- {"source":"é = <<~A \n    é  \n      \n  \n   \n    b\n  #{<<~B} \n    é \n    \n  B\n  c\t\nA\n"}
#--- {"source":"é = <<~'A'\n    é  \n      \n  \n    b\nA\n"}
#--- {"source":"é = <<~A\n    é\n \u00a0    \n      \u00a0\nA\n"}
#--- {"source":"é = <<A \n é \nA\nb = 1 \n", "config":{"AllowInHeredoc":true}}
#--- {"source":"<<~A\n  é \nA\n"}
#--- {"source":"é = 1 \n__END__\nb \n"}
#--- {"source":"é = 'a \n b' \n=begin \n é \n=end \n"}
#--- {"source":"é = 1 "}
#--- {"why": "Without a token before it, `__END__` ends nothing.", "source": "__END__\nx = 1 \n\ty\t\n"}
#--- {"why": "A heredoc's newline is the last token, and the line in the heredoc ends the code.", "source": "x = <<A \n=begin  \n__END__\n=end\ny = 1 \nA\n"}
#--- {"why": "A heredoc's newline is the last token, and the line in the heredoc ends the code.", "source": "f(<<A, <<B)\n#{<<C}\nc\nC\nA\nb \nB\n# c \n__END__\nd \n"}
#--- {"why": "Comments go after the newline, and a block of them doesn't.", "source": "x = <<A\na \nA\n=begin\n__END__ \n__END__\nb \n=end\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "source": "x = 1 \r\r\ny = 2\t\r\r\n\r\r\nz = 3 \r"}
#--- {"why": "Of a heredoc's line, what is after it is the last token.", "source": "<<A;\n__END__\nb \nA\n"}
#--- {"why": "Nothing is after the heredoc on its line, so its end is the last token.", "source": "<<A\\\n__END__\nb \nA\n"}
#--- {"source":" \u00a0#rubocop:disable Layout/TrailingWhitespace\n\t\n"}
