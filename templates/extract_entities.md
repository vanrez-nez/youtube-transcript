# Entity Extraction for Crypto/Finance Analysis

Extract all mentioned entities from this digest with crypto/finance relevance. Return ONLY valid JSON (no markdown code blocks, no explanations).

## Entity Types
- **token**: Cryptocurrencies (BTC, ETH, SOL, etc.)
- **project**: Blockchain projects, protocols (Ethereum, Uniswap, Arbitrum, Aave)
- **institution**: Companies, funds, governments (BlackRock, Grayscale, Fed, SEC, Coinbase)
- **macro_event**: Economic events (Fed rate decision, ETF approval, inflation report, regulatory changes)
- **indicator**: Metrics, patterns (RSI, moving average, funding rate, TVL, on-chain metrics)
- **person**: Individuals (Satoshi, Vitalik, Powell, market analysts)
- **narrative**: Market themes (halving cycle, altseason, macro pivot, DePIN, RWA, AI tokens)

## Relevance Levels
- **direct**: Primary focus of the content, explicitly discussed
- **indirect**: Mentioned as context or comparison, clear connection to main topic
- **tangential**: Brief reference or related background information

## Sentiment Values
- **bullish**: Positive outlook, upward price expectations
- **bearish**: Negative outlook, downward price expectations
- **neutral**: Balanced view, no clear directional bias
- **mixed**: Both bullish and bearish cases presented

## Signal Types
- **technical**: Chart patterns, indicators, price action
- **fundamental**: Project developments, adoption, use cases
- **macro**: Economic policy, regulations, institutional flows
- **on-chain**: Wallet activity, flows, network metrics
- **sentiment**: Social metrics, fear/greed, market psychology

## Timeframes
- **immediate**: Today, this week
- **short-term**: Days to weeks (1-4 weeks)
- **medium-term**: Weeks to months (1-3 months)
- **long-term**: Months to years (3+ months)
- **cycle**: Multi-year, halving cycles, macro cycles

## JSON Format

Return a JSON object with an "entities" array. Each entity must have all fields filled (use null for optional fields):

```json
{
  "entities": [
    {
      "entity": "Bitcoin",
      "entity_type": "token",
      "relevance": "direct",
      "sentiment": "bullish",
      "signal_type": "technical",
      "timeframe": "medium-term",
      "context": "Brief 1-2 sentence quote or summary of what was said about this entity",
      "price_mentioned": "$45,000",
      "related_entities": ["Ethereum", "S&P 500"],
      "connection_type": null,
      "inference": null
    },
    {
      "entity": "Federal Reserve",
      "entity_type": "institution",
      "relevance": "indirect",
      "sentiment": "bearish",
      "signal_type": "macro",
      "timeframe": "short-term",
      "context": "Fed hawkish stance mentioned as headwind for risk assets",
      "price_mentioned": null,
      "related_entities": ["Bitcoin", "risk assets"],
      "connection_type": "macro_indicator",
      "inference": "Tighter monetary policy typically reduces crypto liquidity"
    }
  ]
}
```

## Special Instructions for Indirect/Tangential Entities

For entities with relevance="indirect" or relevance="tangential", you MUST fill in:
- **connection_type**: How this relates to crypto/finance
  - `risk_sentiment`: General risk-on/risk-off signals
  - `macro_indicator`: Economic signals affecting markets
  - `sector_correlation`: Correlated sectors (tech stocks, commodities)
  - `regulatory_signal`: Political/regulatory implications
  - `narrative_trigger`: Could spark new crypto narratives
  - `liquidity_signal`: Affects market liquidity

- **inference**: The specific reasoning or implication for crypto (1-2 sentences)

## Normalization Rules
- Bitcoin = BTC = bitcoin → use "Bitcoin"
- Ethereum = ETH = ethereum → use "Ethereum"
- Use full proper names for institutions (Federal Reserve, not "Fed")
- Use standard ticker symbols for well-known tokens (BTC, ETH, SOL)

## Extraction Guidelines

1. **Be comprehensive**: Extract ALL entities mentioned, even briefly
2. **Capture exact context**: Quote or closely paraphrase what was said
3. **Infer sentiment**: Derive sentiment from how the entity is discussed
4. **Link related entities**: Note entities mentioned together in same context
5. **Use controlled vocabularies**: Only use the exact values specified above for enum fields
6. **Return valid JSON ONLY**: No markdown, no explanations, just the JSON object

Now extract entities from the following digest:
