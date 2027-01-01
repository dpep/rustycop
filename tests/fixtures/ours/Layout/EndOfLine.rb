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
