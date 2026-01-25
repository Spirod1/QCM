/**
 * K6 Soak Test (CDC §22)
 * 
 * Tests system stability under sustained load for 2 hours.
 * Purpose: Detect memory leaks, resource exhaustion, and long-term degradation.
 */

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate } from 'k6/metrics';

// Custom metrics
const errorRate = new Rate('errors');

// Test configuration
export const options = {
    stages: [
        { duration: '5m', target: 100 },   // Ramp up to 100 users
        { duration: '10m', target: 300 },  // Ramp up to 300 users
        { duration: '1h30m', target: 500 }, // Stay at 500 users for 1.5 hours (main soak)
        { duration: '10m', target: 300 },  // Ramp down to 300
        { duration: '5m', target: 0 },     // Ramp down to 0
    ],
    thresholds: {
        http_req_duration: ['p(99)<500', 'p(95)<400', 'p(90)<300'], // Response time SLA
        http_req_failed: ['rate<0.01'], // Error rate < 1%
        errors: ['rate<0.01'],
        http_req_duration: ['avg<200'], // Average response time
    },
};

// Test configuration
const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';

// Test data
const credentials = {
    admin: { username: 'admin', password: 'admin123!' },
    grader: { username: 'grader', password: 'grader123!' },
    student: { username: 'student', password: 'student123!' },
};

export function setup() {
    console.log('Starting soak test...');
    console.log(`Base URL: ${BASE_URL}`);
    console.log('Duration: 2 hours');
    console.log('Max concurrent users: 500');
}

export default function () {
    // Health check
    let res = http.get(`${BASE_URL}/healthz`);
    const healthOk = check(res, {
        'health check status 200': (r) => r.status === 200,
    });
    errorRate.add(!healthOk);

    sleep(1);

    // Student login
    res = http.post(`${BASE_URL}/login`, JSON.stringify(credentials.student), {
        headers: { 'Content-Type': 'application/json' },
    });
    
    const loginOk = check(res, {
        'login status 200': (r) => r.status === 200,
        'login returns session': (r) => {
            try {
                const body = JSON.parse(r.body);
                return body.session_id !== undefined;
            } catch (e) {
                return false;
            }
        },
    });
    errorRate.add(!loginOk);

    if (!loginOk) {
        sleep(5);
        return;
    }

    // Extract session
    let session = null;
    try {
        session = JSON.parse(res.body);
    } catch (e) {
        errorRate.add(true);
        sleep(5);
        return;
    }

    sleep(2);

    // Get user info
    res = http.get(`${BASE_URL}/me`, {
        headers: {
            'Cookie': `session_id=${session.session_id}`,
        },
    });
    
    const meOk = check(res, {
        'me status 200': (r) => r.status === 200,
    });
    errorRate.add(!meOk);

    sleep(3);

    // Browse training decks
    res = http.get(`${BASE_URL}/training/decks`, {
        headers: {
            'Cookie': `session_id=${session.session_id}`,
        },
    });
    
    const decksOk = check(res, {
        'decks status 200': (r) => r.status === 200,
    });
    errorRate.add(!decksOk);

    sleep(5);

    // Get SRS stats
    res = http.get(`${BASE_URL}/training/user/stats`, {
        headers: {
            'Cookie': `session_id=${session.session_id}`,
        },
    });
    
    const statsOk = check(res, {
        'stats status 200': (r) => r.status === 200,
    });
    errorRate.add(!statsOk);

    sleep(10);

    // Logout
    res = http.post(`${BASE_URL}/logout`, null, {
        headers: {
            'Cookie': `session_id=${session.session_id}`,
            'X-CSRF-Token': session.csrf_token,
        },
    });
    
    const logoutOk = check(res, {
        'logout status 200': (r) => r.status === 200,
    });
    errorRate.add(!logoutOk);

    sleep(5);
}

export function teardown(data) {
    console.log('Soak test completed.');
}
