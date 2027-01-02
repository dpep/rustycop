# frozen_string_literal: true

require "json"

# What both halves of the recorder agree on: how inputs and results are written.
module Recording
  module_function

  # Config values JSON cannot express are tagged: a symbol is not a string to
  # the cops that read it, and a regexp is not its source.
  def encode(value)
    case value
    when nil, true, false, Integer then value
    when String
      raise TypeError, "config value is not UTF-8" unless value.dup.force_encoding(Encoding::UTF_8).valid_encoding?

      value
    when Float then value.finite? ? value : { "$float" => value.to_s }
    when Symbol then { "$symbol" => value.to_s }
    when Regexp then { "$regexp" => value.inspect }
    when Array, Set then value.map { |item| encode(item) }
    when Hash then value.to_h { |key, item| [encode_key(key), encode(item)] }
    else raise TypeError, "cannot record a #{value.class} config value"
    end
  end

  # A symbol key reads as it does in YAML, `:any?`.
  def encode_key(key)
    return ":#{key}" if key.is_a?(Symbol)
    raise TypeError, "cannot record the config key #{key.inspect}" if !key.is_a?(String) || key.start_with?(":")

    key
  end

  def decode_key(key) = key.start_with?(":") ? key.delete_prefix(":").to_sym : key

  def decode(value)
    case value
    when Array then value.map { |item| decode(item) }
    when Hash
      case value.keys
      when ["$float"] then { "Infinity" => Float::INFINITY, "-Infinity" => -Float::INFINITY }.fetch(value["$float"])
      when ["$symbol"] then value["$symbol"].to_sym
      when ["$regexp"] then regexp(value["$regexp"])
      else value.to_h { |key, item| [decode_key(key), decode(item)] }
      end
    else value
    end
  end

  def regexp(text)
    _, source, flags = text.match(%r{\A/(.*)/([a-z]*)\z}m).to_a
    options = { "i" => Regexp::IGNORECASE, "x" => Regexp::EXTENDED, "m" => Regexp::MULTILINE, "n" => Regexp::NOENCODING }
    Regexp.new(source, flags.chars.sum { |flag| options.fetch(flag) })
  end

  # One string per line, so that a diff shows lines. Bytes that are not UTF-8
  # cannot be JSON, so such a source is kept as hex.
  def encode_source(source)
    text = source.dup.force_encoding(Encoding::UTF_8)
    return { "hex" => text.unpack1("H*") } unless text.valid_encoding?

    text.empty? ? [""] : text.split("\n", -1)
  end

  def decode_source(lines)
    lines.is_a?(Hash) ? [lines["hex"]].pack("H*").force_encoding(Encoding::UTF_8) : lines.join("\n")
  end

  # Positions come from RuboCop's own JSON formatter, the output we must match.
  def offenses(list, suppressed: false)
    formatter = RuboCop::Formatter::JSONFormatter.new(nil)
    list.select { |offense| offense.disabled? == suppressed }.map do |offense|
      hash = formatter.hash_for_offense(offense)
      at = hash[:location].values_at(:start_line, :start_column, :last_line, :last_column, :length)
      record = { "at" => at, "severity" => hash[:severity].to_s, "message" => hash[:message],
                 "correctable" => hash[:correctable] }
      if (correction = hash[:correction])
        record["safe"] = correction[:safe] ? true : false
        record["edits"] = correction[:edits].map { |edit| edit.values_at(:begin_pos, :end_pos, :replacement) }
      elsif !offense.respond_to?(:corrections) && offense.corrector
        # RuboCop prints edits since 1.92, and had them all along.
        record["edits"] = offense.corrector.as_replacements.map { |range, text| [range.begin_pos, range.end_pos, text] }
      end
      JSON.parse(JSON.generate(record))
    end
  end
end
