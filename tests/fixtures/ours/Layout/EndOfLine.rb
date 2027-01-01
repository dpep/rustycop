#--- {"config":{"EnforcedStyle":"lf"},"source":"a\r\nb\r\n"}
#--- {"config":{"EnforcedStyle":"lf"},"source":"a\nb\r"}
#--- {"config":{"EnforcedStyle":"lf"},"source":"a\nb\r\nc\n"}
#--- {"config":{"EnforcedStyle":"lf"},"source":"a\n__END__\nb\r\n"}
#--- {"config":{"EnforcedStyle":"lf"},"source":"a\n\r\n\n"}
#--- {"config":{"EnforcedStyle":"crlf"},"source":"a\r\nb"}
#--- {"config":{"EnforcedStyle":"crlf"},"source":"a\r\nb\nc\r\n"}
#--- {"config":{"EnforcedStyle":"crlf"},"source":"a\r\nb\r\n"}
#--- {"config":{"EnforcedStyle":"crlf"},"source":"a\nb"}
#--- {"config":{"EnforcedStyle":"crlf"},"source":"a\r\n__END__\nb"}
#--- {"config":{"EnforcedStyle":"crlf"},"others":{"Layout/TrailingEmptyLines":{"Enabled":false}},"source":"a\r\nb"}
#--- {"config":{"EnforcedStyle":"crlf"},"others":{"Layout/TrailingEmptyLines":{"Enabled":true}},"source":"a\r\nb"}
#--- {"config":{"EnforcedStyle":"crlf"},"others":{"Layout/TrailingEmptyLines":{"Enabled":true}},"source":"a\r\nb\n"}
#--- {"why": "Without a token before it, `__END__` ends nothing.", "config": {"EnforcedStyle": "lf"}, "source": "__END__\nx=0\nx=0\r\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "config": {"EnforcedStyle": "lf"}, "source": "x=0\n\r\r\ny=0\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n\r\n#a\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n\r\n#a\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n\t\n#a\r\n#b\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n\t\n#a\r\n#b\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "<<A;\nb\r\nA\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "<<A;\nb\nA\r\n#c\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n#a\n\n#b\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n#a\n\n#b\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n=begin\r\n=end\n#c\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n#a\n=begin\r\n=end\n#c\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "a\n\\\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "<<A\nA\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "2.7", "source": "<<A\nA\n\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n\\\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "<<A\nA\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "<<A\nA\n\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n\\\n\n#a\r\n"}
#--- {"config": {"EnforcedStyle": "lf"}, "ruby": "3.4", "source": "a\n \\\n\\\n  #a\r\n"}
