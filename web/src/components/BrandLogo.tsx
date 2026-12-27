interface BrandLogoProps {
  size?: number;
}

export function BrandLogo({ size = 38 }: BrandLogoProps) {
  return (
    <div className="brand-mark">
      <svg
        width={size}
        height={size}
        viewBox="0 0 64 64"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-hidden="true"
        style={{ flexShrink: 0, display: "block" }}
      >
        {/* Left Graphite X Arms */}
        <path
          d="M11 9H23L34 25L29 32L11 17V9Z"
          fill="#2B2E36"
          stroke="#4B505E"
          strokeWidth="1.6"
          strokeLinejoin="round"
        />
        <path
          d="M11 55H23L34 39L29 32L11 47V55Z"
          fill="#2B2E36"
          stroke="#4B505E"
          strokeWidth="1.6"
          strokeLinejoin="round"
        />

        {/* Right Burnt Orange Chevron Wings */}
        <path
          d="M30 32L43 9H55L40 32L55 55H43L30 32Z"
          fill="#F07836"
          stroke="#FF9257"
          strokeWidth="1.2"
          strokeLinejoin="round"
        />

        {/* High-contrast Circuit Traces */}
        <path d="M13 15L29 32" stroke="#F4E8DC" strokeWidth="2.6" strokeLinecap="round" />
        <path d="M8 32H29" stroke="#F07836" strokeWidth="3.2" strokeLinecap="round" />
        <path d="M13 49L29 32" stroke="#F4E8DC" strokeWidth="2.6" strokeLinecap="round" />

        {/* Output Trace & Forward Arrow */}
        <path d="M33 32H48" stroke="#F4E8DC" strokeWidth="2.6" strokeLinecap="round" />
        <path d="M48 24L58 32L48 40L44.5 36.5L50 32L44.5 27.5L48 24Z" fill="#F07836" />

        {/* 3 Input Nodes */}
        <circle cx="13" cy="15" r="5.5" fill="#18191C" stroke="#F4E8DC" strokeWidth="2.2" />
        <circle cx="13" cy="15" r="2.7" fill="#F07836" />

        <circle cx="8" cy="32" r="5.5" fill="#18191C" stroke="#F4E8DC" strokeWidth="2.2" />
        <circle cx="8" cy="32" r="2.7" fill="#F07836" />

        <circle cx="13" cy="49" r="5.5" fill="#18191C" stroke="#F4E8DC" strokeWidth="2.2" />
        <circle cx="13" cy="49" r="2.7" fill="#F07836" />

        {/* Central Hub */}
        <circle cx="30" cy="32" r="6" fill="#18191C" stroke="#F4E8DC" strokeWidth="2.4" />
        <circle cx="30" cy="32" r="3" fill="#F07836" />
      </svg>
      <span className="brand-wordmark">
        APIResilience<span className="brand-accent">-X</span>
      </span>
    </div>
  );
}
