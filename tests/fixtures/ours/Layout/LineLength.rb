#--- {"why": "Without a token before it, `__END__` ends nothing.", "config": {"Max": 20}, "source": "__END__\nputs(1111111111111111111111111111)\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "config": {"Max": 20}, "source": "a = 1\r\r\n  # aaaaaaaaaaaaaaaaaaaaaaaaaaa\r\r\nfoo bar: '1000000000000', baz: '1000'\r"}
#--- {"config": {"Max": 20}, "source": ";# a comment that is long\n"}
#--- {"config": {"Max": 20}, "source": "a;\n#\n;# a comment that is long\n"}
#--- {"source": "=begin\na # rubocop:disable Layout/LineLength\n=end\na = '# rubocop:disable Foo/Bar' # rubocop:disable Foo/Baz\n# # rubocop:disable Foo/Baz\n", "config": {"Max": 4, "AllowCopDirectives": true}}
